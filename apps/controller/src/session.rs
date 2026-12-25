//! Joins the parts: a reading goes in, keys and clicks come out.
//!
//! Everything here runs on the input thread, and nothing here waits.

use crate::settings::Settings;
use brain::{Brain, Decision, Desk, Mode, News, OffReason, View};
use model::tuning::showing as tune;
use model::{Action, Area, Feel, PadEvent, PadId, PadInfo, PadRecord, PcKey, Vec2};
use motion::Motion;
use screen::{ButtonNames, Mood};
use sender::{Outlet, Sender};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use targets::{Board, When};
use words::{Guess, Request};

/// One screen, as far as the session cares.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    /// All of it.
    pub all: Area,
    /// Without the taskbar.
    pub free: Area,
    /// How much Windows enlarges things on it.
    pub zoom: f32,
}

/// What floats on the desktop right now.
#[derive(Clone, Debug, PartialEq)]
pub struct Show {
    /// The mode, for the colour of the icon.
    pub mode: Mode,
    /// The keyboard, while it is open.
    pub keyboard: Option<View>,
    /// Names of this controller's buttons.
    pub names: ButtonNames,
    /// The list of quick actions.
    pub quick: bool,
    /// A line for the person.
    pub sign: Option<(String, Mood)>,
    /// The screen to show it on.
    pub place: Place,
    /// Up there, because the text being typed is further down.
    pub at_top: bool,
    /// The controller and its battery, for the menu.
    pub pad: String,
}

/// Something for the session to know.
#[derive(Clone, Debug, PartialEq)]
pub enum Told {
    /// From a controller.
    Pad(PadEvent),
    /// From the word guesser.
    Guess(Guess),
    /// From Windows.
    News(News),
    /// The window in front can't be controlled.
    OutOfReach,
    /// Other settings.
    Settings(Settings),
    /// A line to show.
    Say(String, Mood),
}

/// What the session wants from the thread around it.
#[derive(Clone, Debug, PartialEq)]
pub enum Wish {
    /// Ask the word guesser.
    Ask(Request),
    /// Let the person feel or see this on that controller.
    Feel(PadId, Feel),
    /// Write this down for later.
    Log(String),
}

struct Pad {
    info: PadInfo,
    battery: Option<(u8, bool)>,
    /// The lowest battery warning that was given.
    warned: u8,
}

/// Battery levels that get a warning.
const LOW: [u8; 2] = [20, 10];

struct Sign {
    text: String,
    mood: Mood,
    until_us: u64,
}

/// The input thread's side of the app.
pub struct Session<O: Outlet> {
    brain: Brain,
    motion: Motion,
    sender: Sender<O>,
    settings: Settings,
    pads: BTreeMap<PadId, Pad>,
    active: Option<PadId>,
    before: Option<PadRecord>,
    board: Arc<Board>,
    when: When,
    screens: Box<dyn Fn(Vec2) -> Option<Place>>,
    place: Place,
    sign: Option<Sign>,
    quick_since_us: Option<u64>,
    at_top: bool,
    now_us: u64,
}

impl<O: Outlet> Session<O> {
    /// `screens` tells which screen a place is on.
    pub fn new(
        outlet: O,
        settings: Settings,
        board: Arc<Board>,
        screens: impl Fn(Vec2) -> Option<Place> + 'static,
    ) -> Self {
        let place = Area::new(0.0, 0.0, 1920.0, 1080.0);
        Self {
            brain: Brain::new(settings.brain),
            motion: Motion::new(),
            sender: Sender::new(outlet),
            settings,
            pads: BTreeMap::new(),
            active: None,
            before: None,
            board,
            when: When::default(),
            place: screens(Vec2::ZERO).unwrap_or(Place { all: place, free: place, zoom: 1.0 }),
            screens: Box::new(screens),
            sign: None,
            quick_since_us: None,
            at_top: false,
            now_us: 0,
        }
    }

    /// Keys and mouse buttons that are down.
    pub const fn held(&self) -> &BTreeSet<PcKey> {
        self.sender.held()
    }

    /// Takes in one thing and does what follows from it.
    pub fn take(&mut self, told: Told, now_us: u64) -> Vec<Wish> {
        self.now_us = now_us;
        let mut wishes = Vec::new();
        match told {
            Told::Pad(PadEvent::Connected(info)) => self.connected(info, &mut wishes),
            Told::Pad(PadEvent::Lost(pad)) => self.lost(pad, &mut wishes),
            Told::Pad(PadEvent::Record(record)) => self.reading(&record, &mut wishes),
            Told::Pad(PadEvent::Battery { pad, percent, charging }) => self.battery(pad, percent, charging),
            Told::Pad(PadEvent::Trouble(what)) => {
                wishes.push(Wish::Log(what.clone()));
                self.say(what, Mood::Warning);
            }
            Told::Guess(guess) => {
                let decision = self.brain.answer(guess);
                self.carry_out(decision, &mut wishes);
            }
            Told::News(news) => self.news(news, &mut wishes),
            Told::OutOfReach => self.say(
                "This window runs as administrator, so Windows blocks the controller there.",
                Mood::Warning,
            ),
            Told::Settings(settings) => {
                self.settings = settings;
                self.brain.set_preferences(settings.brain);
                if !settings.brain.lock_on {
                    self.board.wipe();
                }
            }
            Told::Say(text, mood) => self.say(text, mood),
        }
        wishes
    }

    /// Asks for a new look at the screen when it is time.
    pub fn look_around(&mut self, now_us: u64) {
        if self.settings.brain.lock_on && self.brain.mode() == Mode::Moving && self.when.due(now_us) {
            self.board.ask(self.place.all);
        }
    }

    /// What should float on the desktop now.
    pub fn show(&mut self, now_us: u64) -> Show {
        self.sign.take_if(|sign| now_us >= sign.until_us);
        let pad = self.active.and_then(|id| self.pads.get(&id));
        let quick = self.quick_since_us.is_some_and(|t| now_us.saturating_sub(t) >= tune::QUICK_AFTER_US);
        Show {
            mode: self.brain.mode(),
            keyboard: self.brain.keyboard(),
            names: ButtonNames(pad.map_or(model::PadFamily::Other, |p| p.info.family)),
            quick,
            sign: self.sign.as_ref().map(|s| (s.text.clone(), s.mood)),
            place: self.place,
            at_top: self.at_top,
            pad: pad.map_or_else(|| "No controller".into(), Pad::describe),
        }
    }

    fn say(&mut self, text: impl Into<String>, mood: Mood) {
        let is_warning = |sign: &Sign| sign.mood == Mood::Warning && self.now_us < sign.until_us;
        if mood == Mood::Moving && self.sign.as_ref().is_some_and(is_warning) {
            // Good news can wait until the warning has been read.
            return;
        }
        let text = text.into();
        // Longer lines stay longer, so they can be read to the end.
        let until_us = self.now_us + tune::SIGN_US + text.len() as u64 * tune::SIGN_LETTER_US;
        self.sign = Some(Sign { text, mood, until_us });
    }

    fn names(&self) -> ButtonNames {
        let pad = self.active.and_then(|id| self.pads.get(&id));
        ButtonNames(pad.map_or(model::PadFamily::Other, |p| p.info.family))
    }

    fn connected(&mut self, info: PadInfo, wishes: &mut Vec<Wish>) {
        wishes.push(Wish::Log(format!(
            "controller: {} {:?} over {:?}, {:?}",
            info.name, info.family, info.link, info.abilities
        )));
        let id = info.id;
        self.pads.insert(id, Pad { info, battery: None, warned: u8::MAX });
        if self.active.is_none() {
            self.use_pad(id, wishes);
        }
    }

    fn use_pad(&mut self, id: PadId, wishes: &mut Vec<Wish>) {
        let Some(pad) = self.pads.get(&id) else { return };
        let (abilities, name) = (pad.info.abilities, pad.info.name.clone());
        self.active = Some(id);
        self.motion = Motion::new();
        self.before = None;
        let decision = self.brain.happened(News::PadBack(abilities));
        self.carry_out(decision, wishes);
        if self.brain.mode() == Mode::Moving {
            let names = self.names();
            let (top, l1) = (names.of(model::Button::Top), names.of(model::Button::L1));
            self.say(format!("{name} is on. {top} types, hold {l1} for more."), Mood::Moving);
        }
    }

    fn lost(&mut self, id: PadId, wishes: &mut Vec<Wish>) {
        if self.pads.remove(&id).is_none() {
            return;
        }
        wishes.push(Wish::Log("controller gone".into()));
        if self.active != Some(id) {
            return;
        }
        self.active = None;
        self.before = None;
        let decision = self.brain.happened(News::PadLost);
        self.carry_out(decision, wishes);
        self.say("The controller is gone. Nothing is held down.", Mood::Off);
        if let Some(other) = self.pads.keys().next().copied() {
            self.use_pad(other, wishes);
        }
    }

    fn reading(&mut self, record: &PadRecord, wishes: &mut Vec<Wish>) {
        let pressed = record.buttons != model::ButtonSet::EMPTY;
        if self.active != Some(record.pad) {
            // Another controller takes over when it is used and this one is not.
            let resting = self.before.is_none_or(|b| b.buttons == model::ButtonSet::EMPTY);
            if !(pressed && resting && self.pads.contains_key(&record.pad)) {
                return;
            }
            self.use_pad(record.pad, wishes);
        }
        if self.before.replace(*record).is_some_and(|before| is_touched(record, &before)) {
            self.when.used(record.time_us);
        }
        let turned = record.motion.map_or(Vec2::ZERO, |m| self.motion.step(&m, record.time_us));
        let pointer = self.sender.pointer();
        if !self.place.all.contains(pointer)
            && let Some(place) = (self.screens)(pointer)
        {
            self.place = place;
            self.board.wipe();
            self.when.changed(record.time_us);
        }
        let targets = self.board.targets();
        let desk = Desk { pointer, screen: self.place.all, targets: &targets };
        let decision = self.brain.step(record, self.settings.flip.turn(turned), &desk);
        self.carry_out(decision, wishes);
    }

    fn battery(&mut self, id: PadId, percent: u8, charging: bool) {
        let Some(pad) = self.pads.get_mut(&id) else { return };
        pad.battery = Some((percent, charging));
        if charging {
            pad.warned = u8::MAX;
            return;
        }
        let Some(level) = LOW.into_iter().filter(|level| percent <= *level).min() else { return };
        if level < pad.warned {
            pad.warned = level;
            self.say(format!("The controller's battery is at {percent} percent."), Mood::Warning);
        }
    }

    fn news(&mut self, news: News, wishes: &mut Vec<Wish>) {
        if news == News::OtherWindow {
            self.board.wipe();
            self.when.changed(self.now_us);
            self.choose_side();
        }
        let decision = self.brain.happened(news);
        self.carry_out(decision, wishes);
    }

    /// Puts the keyboard on the side of the screen that the pointer, and so
    /// most likely the text, is not on.
    fn choose_side(&mut self) {
        self.at_top = self.sender.pointer().y > self.place.all.middle().y;
    }

    fn carry_out(&mut self, decision: Decision, wishes: &mut Vec<Wish>) {
        let mode = self.brain.mode();
        for action in &decision.actions {
            match action {
                Action::Scroll(_) => {
                    self.board.wipe();
                    self.when.scrolled(self.now_us);
                }
                Action::Down(_) | Action::Up(_) => self.when.changed(self.now_us),
                Action::ReleaseAll => self.entered(mode),
                Action::Feel(feel) => {
                    let wanted = self.settings.rumble || matches!(feel, Feel::Light(..));
                    if let (Some(pad), true) = (self.active, wanted) {
                        wishes.push(Wish::Feel(pad, *feel));
                    }
                }
                Action::Edit(_) | Action::MoveBy(_) | Action::MoveTo(_) => {}
            }
        }
        self.sender.carry_out(&decision.actions);
        wishes.extend(decision.ask.map(Wish::Ask));
    }

    /// A mode has just begun.
    fn entered(&mut self, mode: Mode) {
        let was_quick = self.quick_since_us.take().is_some();
        match mode {
            Mode::Typing => self.choose_side(),
            Mode::Quick => self.quick_since_us = Some(self.now_us),
            Mode::Moving => {
                if !was_quick {
                    self.when.changed(self.now_us);
                }
                if self.sign.as_ref().is_some_and(|sign| sign.mood == Mood::Off) {
                    self.say("The controller is on.", Mood::Moving);
                }
            }
            Mode::Off(OffReason::Person) => {
                let names = self.names();
                let (share, options) = (names.of(model::Button::Share), names.of(model::Button::Options));
                self.say(
                    format!("The controller is off. Hold {share} and {options} to switch it on."),
                    Mood::Off,
                );
            }
            Mode::Off(OffReason::Game) => {
                self.say("A game is in front, so the controller is left to it.", Mood::Off);
            }
            Mode::Off(OffReason::PadLost | OffReason::Locked) => {}
        }
    }
}

impl Pad {
    fn describe(&self) -> String {
        match self.battery {
            Some((percent, true)) => format!("{}, charging, {percent} percent", self.info.name),
            Some((percent, false)) => format!("{}, battery {percent} percent", self.info.name),
            None => self.info.name.clone(),
        }
    }
}

/// Is somebody using the controller, or does it only lie there?
fn is_touched(now: &PadRecord, before: &PadRecord) -> bool {
    let away = |stick: Vec2| stick.length() > model::tuning::moving::STICK_DEAD;
    now.buttons != before.buttons
        || away(now.left_stick)
        || away(now.right_stick)
        || now.left_trigger > 0.1
        || now.right_trigger > 0.1
        || now.touches.iter().any(Option::is_some)
}

#[cfg(test)]
mod tests;
