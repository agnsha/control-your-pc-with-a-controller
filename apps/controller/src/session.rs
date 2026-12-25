//! Joins the parts: a reading goes in, keys and clicks come out.
//!
//! Everything here runs on the input thread, and nothing here waits.

use crate::settings::Settings;
use crate::troubles::signs;
use brain::{Brain, Decision, Desk, Dictation, Does, Habits, Mode, News, OffReason, View, dictation};
use model::tuning::{hearing, reading, showing as tune};
use model::{
    Action, Area, ButtonSet, Feel, Link, MenuStep, PadEvent, PadId, PadInfo, PadRecord, PcKey, Target,
    TextEdit, Vec2,
};
use motion::{HoldStillState, Motion};
use screen::{ButtonNames, Learned, Mood};
use sender::{Outlet, Sender};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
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
    /// All of the screen after this one; this one when there is no other.
    pub next: Area,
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
    /// The quick wheel, and the slice that is chosen.
    pub quick: bool,
    /// Counted from the top, clockwise.
    pub slice: Option<usize>,
    /// What the slices do.
    pub slices: [Does; 8],
    /// A line for the person.
    pub sign: Option<(String, Mood)>,
    /// The screen to show it on.
    pub place: Place,
    /// Up there, because the text being typed is further down.
    pub at_top: bool,
    /// The controller and its battery, for the menu.
    pub pad: String,
    /// The thing the pointer goes to or holds on to.
    pub aim: Option<Area>,
    /// What the person most likely goes to next.
    pub next: Option<Area>,
    /// The controller, while there is one.
    pub device: Option<Device>,
    /// What is pressed and pushed, while the app's window wants to know.
    pub live: Option<Live>,
    /// What was learned, for the same window.
    pub learned: Option<Learned>,
    /// Where the pointer is, while something floats on it.
    pub pointer: Option<Vec2>,
    /// The dot of light is on it.
    pub laser: bool,
    /// Goes up when the person asks where the pointer is.
    pub searches: u32,
    /// What is heard now is a command, not words to type.
    pub commanding: bool,
}

/// A controller, as the window shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct Device {
    /// What it calls itself.
    pub name: String,
    /// By cable or not.
    pub link: Link,
    /// Percent, and whether it is charging.
    pub battery: Option<(u8, bool)>,
    /// It has motion sensors.
    pub gyro: bool,
}

/// The hands on the controller.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Live {
    /// Buttons that are down.
    pub buttons: ButtonSet,
    /// The left and the right stick.
    pub sticks: [Vec2; 2],
    /// The left and the right trigger, from 0 to 1.
    pub triggers: [f32; 2],
    /// Fingers on the touchpad.
    pub touches: [Option<Vec2>; 2],
}

impl Live {
    /// In steps that can be seen, so that a trembling sensor alone does not
    /// draw the window again.
    fn of(record: &PadRecord) -> Self {
        let step = |v: f32| (v * 50.0).round() / 50.0;
        let round = |v: Vec2| Vec2::new(step(v.x), step(v.y));
        Self {
            buttons: record.buttons,
            sticks: [round(record.left_stick), round(record.right_stick)],
            triggers: [step(record.left_trigger), step(record.right_trigger)],
            touches: record.touches.map(|t| t.map(|t| round(t.at))),
        }
    }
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
    /// Whether the window in front refuses to be controlled.
    OutOfReach(bool),
    /// A screen was added, removed, turned or enlarged, or the taskbar moved.
    ScreensChanged,
    /// Measure how much the resting controller seems to turn.
    HoldStill,
    /// Other settings.
    Settings(Settings),
    /// A line to show.
    Say(String, Mood),
    /// What the person said, to be typed or, for a command, understood.
    Dictated(String),
    /// Another program is in front. The number stands for its name.
    Program(u64),
    /// The app's window opened or closed.
    Window(bool),
    /// What was learned earlier, or nothing, to start over.
    Habits(Box<Habits>),
    /// Which day it is, counted since 1970.
    Day(u32),
    /// The real mouse is in use; with a place when it just clicked there.
    Mouse(Option<Vec2>),
    /// Do this action, chosen in the quick menu or said aloud.
    Run(Does),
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
    /// Open what the shortcut of this number stands for.
    Open(u8),
    /// A step of the quick menu, for the desktop thread.
    Menu(MenuStep),
    /// Find out what was meant by these words, and do it.
    Command(String),
    /// Read the selection or the thing under the pointer aloud, or stop.
    Read,
}

struct Pad {
    info: PadInfo,
    battery: Option<(u8, bool)>,
    /// The lowest battery warning that was given.
    warned: u8,
    /// Since when this pad has asked to take over.
    asks_since_us: Option<u64>,
}

/// Lines that wait at most.
const SIGNS_WAITING: usize = 4;

/// Battery levels that get a warning.
const LOW: [u8; 2] = [20, 10];

/// The light when it is not to show anything.
const PLAIN_LIGHT: Feel = Feel::Light(0, 40, 90);

/// The colour of the light with a nearly empty battery.
const LOW_LIGHT: Feel = Feel::Light(255, 40, 0);

/// Where the measuring of a resting controller stands.
#[derive(Clone, Copy, Debug)]
enum Stillness {
    Known,
    Wanted { at_us: u64 },
    Measuring,
}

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
    /// What was on the screen at the last reading.
    seen: Arc<[Target]>,
    when: When,
    screens: Box<dyn Fn(Vec2) -> Option<Place>>,
    place: Place,
    sign: Option<Sign>,
    /// Lines that wait until a warning has been read.
    waiting: VecDeque<(String, Mood)>,
    quick_since_us: Option<u64>,
    signal: Signal,
    stillness: Stillness,
    /// Where the pointer was when typing began.
    typing_at: Option<Vec2>,
    at_top: bool,
    now_us: u64,
    program: u64,
    window_open: bool,
    /// When the person clicked something, until what was learned is kept.
    learned_us: Option<u64>,
    shows_low: bool,
    rest: Rest,
    /// Until when something floats on the pointer.
    found: (u32, u64),
    /// For the window. Counting it anew for each picture would be a waste.
    knows: Option<Learned>,
    /// What was dictated last, while it can still be taken back.
    typed: Option<Typed>,
    /// How often reading aloud and refused commands were seen to be asked.
    asked: (u32, u32),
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
            seen: Arc::default(),
            when: When::default(),
            place: screens(Vec2::ZERO).unwrap_or(Place { all: place, free: place, zoom: 1.0, next: place }),
            screens: Box::new(screens),
            sign: None,
            waiting: VecDeque::new(),
            quick_since_us: None,
            signal: Signal::default(),
            stillness: Stillness::Known,
            typing_at: None,
            at_top: false,
            now_us: 0,
            program: 0,
            window_open: false,
            learned_us: None,
            shows_low: false,
            rest: Rest::default(),
            found: (0, 0),
            knows: None,
            typed: None,
            asked: (0, 0),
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
            Told::Pad(PadEvent::Battery { pad, percent, charging }) => {
                self.battery(pad, percent, charging);
                self.warn_with_light(&mut wishes);
            }
            Told::Pad(PadEvent::Trouble(what)) => {
                wishes.push(Wish::Log(what.clone()));
                self.say(what, Mood::Warning);
            }
            Told::Guess(guess) => {
                let decision = self.brain.answer(guess);
                self.carry_out(decision, &mut wishes);
            }
            Told::News(news) => self.news(news, &mut wishes),
            Told::OutOfReach(is) => {
                self.sender.out_of_reach(is);
                if is {
                    self.say(signs::OUT_OF_REACH, Mood::Warning);
                }
            }
            Told::ScreensChanged => self.find_screen(),
            Told::HoldStill => {
                if self.active.is_some() {
                    self.stillness = Stillness::Wanted { at_us: self.now_us + tune::PUT_DOWN_US };
                    // They asked for this just now, so it comes before
                    // whatever else is on the sign.
                    (self.sign, self.waiting) = (None, VecDeque::new());
                    self.say("Put the controller on a table and let go of it.", Mood::Warning);
                }
            }
            Told::Settings(settings) => {
                let light = self.settings.light != settings.light;
                self.settings = settings;
                if let (Some(pad), true) = (self.active, light) {
                    wishes.push(Wish::Feel(pad, self.colour(self.brain.light())));
                }
                self.brain.set_preferences(settings.brain);
                if !settings.brain.lock_on {
                    self.board.wipe();
                }
            }
            Told::Say(text, mood) => self.say(text, mood),
            Told::Dictated(text) => {
                // Not after speaking was closed, or begun again.
                if self.brain.mode() == (Mode::Writing { listening: false }) {
                    if self.brain.commanding() {
                        wishes.push(Wish::Command(text));
                        // Closes the line.
                        let decision = self.brain.run(Does::Nothing, self.place.all);
                        self.carry_out(decision, &mut wishes);
                    } else {
                        self.write(&text);
                    }
                }
            }
            Told::Program(program) => self.program = program,
            Told::Window(open) => {
                self.window_open = open;
                self.knows = None;
            }
            Told::Day(day) => self.brain.set_day(day),
            Told::Mouse(click) => self.mouse(click),
            Told::Run(does) => {
                if does == Does::Middle {
                    self.find_screen();
                }
                let decision = self.brain.run(does, self.place.all);
                self.carry_out(decision, &mut wishes);
            }
            Told::Habits(habits) => {
                self.brain.set_habits(*habits);
                self.knows = None;
                self.learned_us = None;
            }
        }
        wishes
    }

    /// Types what was dictated, or takes back what was typed before.
    fn write(&mut self, heard: &str) {
        let pointer = self.sender.pointer();
        let actions = match dictation(heard, self.settings.no_fillers) {
            Dictation::Nothing => return,
            Dictation::ScratchLast => {
                let fresh = |typed: &Typed| {
                    typed.program == self.program
                        && typed.pointer.distance(pointer) <= tune::MOUSE_MOVED * self.place.zoom
                        && self.now_us.saturating_sub(typed.at_us) < hearing::SCRATCH_WITHIN_US
                };
                let Some(typed) = self.typed.take().filter(fresh) else {
                    self.say(signs::NOTHING_TO_SCRATCH, Mood::Warning);
                    return;
                };
                vec![Action::Edit(TextEdit::Erase(typed.letters))]
            }
            Dictation::Type(text) => {
                let typed = Typed {
                    letters: text.chars().count(),
                    at_us: self.now_us,
                    program: self.program,
                    pointer,
                };
                self.typed = Some(typed);
                let mut actions = Vec::new();
                for (i, line) in text.split('\n').enumerate() {
                    if i > 0 {
                        // With Shift, so that a chat does not send the message.
                        actions.extend([Action::Down(PcKey::Shift), Action::Down(PcKey::Enter)]);
                        actions.extend([Action::Up(PcKey::Enter), Action::Up(PcKey::Shift)]);
                    }
                    if !line.is_empty() {
                        actions.push(Action::Edit(TextEdit::Type(line.to_owned())));
                    }
                }
                actions
            }
        };
        self.when.changed(self.now_us);
        self.sender.carry_out(&actions);
    }

    /// The real mouse, when it is to teach: a look at the screen while it is
    /// used, and at a click a note of what was under it.
    fn mouse(&mut self, click: Option<Vec2>) {
        let off =
            matches!(self.brain.mode(), Mode::Off(OffReason::Person | OffReason::Game | OffReason::Locked));
        if !self.settings.learn_mouse || off {
            return;
        }
        let Some(at) = click else {
            self.find_screen();
            self.board.ask(self.place.all);
            return;
        };
        self.typed = None;
        // The app's own click, with the controller, was counted already.
        if self.sender.held().contains(&PcKey::MouseLeft) {
            return;
        }
        let targets = self.board.targets();
        let desk = Desk { pointer: at, screen: self.place.all, targets: &targets, program: self.program };
        self.brain.mouse_clicked(at, &desk);
        self.learned_us.get_or_insert(self.now_us);
        self.knows = None;
    }

    /// What was learned since the last time, now and then or `at_once`.
    pub fn learned(&mut self, now_us: u64, at_once: bool) -> Option<Habits> {
        let due = |since: &mut u64| at_once || now_us.saturating_sub(*since) >= tune::KEEP_LEARNED_US;
        self.learned_us.take_if(due).map(|_| self.brain.habits().clone())
    }

    /// Asks for a new look at the screen when it is time.
    pub fn look_around(&mut self, now_us: u64) {
        self.sender.make_up();
        let moving = matches!(self.brain.mode(), Mode::Moving | Mode::Writing { .. });
        if self.settings.brain.lock_on && moving && self.when.due(now_us) {
            self.when.found(self.board.targets());
            self.board.ask(self.place.all);
        }
    }

    /// Nobody has touched the controller for a while.
    pub const fn rests(&self, now_us: u64) -> bool {
        self.when.resting(now_us)
    }

    /// What should float on the desktop now.
    pub fn show(&mut self, now_us: u64) -> Show {
        if self.sign.take_if(|sign| now_us >= sign.until_us).is_some()
            && let Some((text, mood)) = self.waiting.pop_front()
        {
            self.now_us = now_us;
            self.say(text, mood);
        }
        if self.found.0 != self.brain.searches() {
            self.found = (self.brain.searches(), now_us + tune::FOUND_US);
        }
        let on_pointer = self.brain.laser() || now_us < self.found.1;
        if self.window_open && self.knows.is_none() {
            self.knows = Some(learned(self.brain.habits()));
        }
        let pad = self.active.and_then(|id| self.pads.get(&id));
        let quick = self.quick_since_us.is_some_and(|t| now_us.saturating_sub(t) >= tune::QUICK_AFTER_US);
        Show {
            mode: self.brain.mode(),
            keyboard: self.brain.keyboard(),
            names: ButtonNames(pad.map_or(model::PadFamily::Other, |p| p.info.family)),
            quick,
            slice: self.brain.slice(),
            slices: self.settings.brain.slices,
            sign: self.sign.as_ref().map(|s| (s.text.clone(), s.mood)),
            place: self.place,
            at_top: self.at_top,
            pad: pad.map_or_else(|| "No controller".into(), Pad::describe),
            aim: self.brain.aim().filter(|_| self.settings.frame),
            next: self.brain.next_guess(self.sender.pointer()).map(|t| t.area),
            device: pad.map(|p| Device {
                name: p.info.name.clone(),
                link: p.info.link,
                battery: p.battery,
                gyro: p.info.abilities.gyro,
            }),
            live: self.before.as_ref().filter(|_| self.window_open).map(Live::of),
            learned: self.knows.clone().filter(|_| self.window_open),
            pointer: on_pointer.then(|| self.sender.pointer()),
            laser: self.brain.laser(),
            searches: self.brain.searches(),
            commanding: self.brain.commanding(),
        }
    }

    fn say(&mut self, text: impl Into<String>, mood: Mood) {
        let text = text.into();
        let warning = self.sign.as_ref().filter(|s| s.mood == Mood::Warning && self.now_us < s.until_us);
        if mood == Mood::Off {
            // Whatever waited is no longer true.
            self.waiting.clear();
        } else if let Some(warning) = warning {
            if warning.text != text && self.waiting.len() < SIGNS_WAITING {
                self.waiting.push_back((text, mood));
            }
            return;
        }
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
        self.pads.insert(id, Pad { info, battery: None, warned: u8::MAX, asks_since_us: None });
        if self.active.is_none() {
            self.use_pad(id, wishes);
        } else if let Some(pad) = self.pads.get(&id) {
            let names = ButtonNames(pad.info.family);
            let (share, options) = (names.of(model::Button::Share), names.of(model::Button::Options));
            let text = format!("{} is here too. Hold its {share} and {options} to use it.", pad.info.name);
            self.say(text, Mood::Moving);
        }
    }

    fn use_pad(&mut self, id: PadId, wishes: &mut Vec<Wish>) {
        let Some(pad) = self.pads.get(&id) else { return };
        let (abilities, name) = (pad.info.abilities, pad.info.name.clone());
        self.active = Some(id);
        if self.signal.of != Some(id) {
            self.motion = Motion::new();
            self.signal = Signal { of: Some(id), ..Signal::default() };
        }
        // Else it was only out of reach for a moment, and what is known about
        // its sensors and its signal still holds.
        self.stillness = Stillness::Known;
        self.before = None;
        let decision = self.brain.happened(News::PadBack(abilities));
        self.carry_out(decision, wishes);
        if self.brain.mode() == Mode::Moving {
            let names = self.names();
            let speaks = self.settings.brain.layout.each().find(|(_, does)| *does == Does::Speak);
            let speaks = speaks.map_or(String::new(), |(b, _)| format!("{} to speak, ", names.of(b)));
            // One button to remember, when there is one.
            let menu = self.settings.brain.layout.each().find(|(_, does)| *does == Does::QuickMenu);
            let more = menu.map_or_else(
                || format!("hold {} for more.", names.of(model::Button::L1)),
                |(b, _)| format!("{} for everything else.", names.of(b)),
            );
            self.say(format!("{name} is on. {speaks}{more}"), Mood::Moving);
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
        self.say(signs::GONE, Mood::Off);
        if let Some(other) = self.pads.keys().next().copied() {
            self.use_pad(other, wishes);
        }
    }

    fn reading(&mut self, record: &PadRecord, wishes: &mut Vec<Wish>) {
        if self.active != Some(record.pad) {
            if self.asks_long_enough(record) {
                self.use_pad(record.pad, wishes);
            } else {
                return;
            }
        }
        if self.before.replace(*record).is_some_and(|before| is_touched(record, &before)) {
            self.when.used(record.time_us);
        }
        let turned = record.motion.map_or(Vec2::ZERO, |m| self.motion.step(&m, record.time_us));
        let pointer = self.sender.pointer();
        if !self.place.all.contains(pointer) {
            self.find_screen();
        }
        let targets = self.board.targets();
        let desk = Desk { pointer, screen: self.place.all, targets: &targets, program: self.program };
        if !Arc::ptr_eq(&self.seen, &targets) {
            self.brain.look_ahead(&desk);
            self.seen = Arc::clone(&targets);
        }
        let decision = self.brain.step(record, self.settings.flip.turn(turned), &desk);
        self.carry_out(decision, wishes);
        self.check_mouse(pointer, wishes);
        self.check_hands(record, wishes);
        self.check_stillness();
        self.check_rest(record, wishes);
        let wireless = self.pads.get(&record.pad).is_some_and(|p| p.info.link != model::Link::Cable);
        if wireless && self.signal.is_weak(record) {
            wishes.push(Wish::Log("weak signal".into()));
            self.say(signs::WEAK, Mood::Warning);
        }
    }

    /// Only one controller is in charge. Another one takes over when its
    /// Share and Options are held for a second.
    fn asks_long_enough(&mut self, record: &PadRecord) -> bool {
        let Some(pad) = self.pads.get_mut(&record.pad) else { return false };
        let both = record.buttons.has(model::Button::Share) && record.buttons.has(model::Button::Options);
        if !both {
            pad.asks_since_us = None;
            return false;
        }
        let since = *pad.asks_since_us.get_or_insert(record.time_us);
        record.time_us.saturating_sub(since) >= model::tuning::moving::HOLD_FOR_OFF_US
    }

    /// The last safety net: with no finger on the controller, nothing may be
    /// down. If this ever finds something, the brain has a mistake.
    fn check_hands(&mut self, record: &PadRecord, wishes: &mut Vec<Wish>) {
        let empty = record.buttons == model::ButtonSet::EMPTY
            && record.left_trigger < 0.05
            && record.right_trigger < 0.05;
        // Drag lock holds the left button with no finger on anything.
        let meant = self.brain.dragging() && self.sender.held().iter().eq([&PcKey::MouseLeft]);
        if empty && !meant && !self.sender.held().is_empty() {
            wishes.push(Wish::Log(format!("a mistake: {:?} stayed down", self.sender.held())));
            self.sender.release_all();
        }
    }

    /// The app leaves the pointer alone while the keyboard is open. If it
    /// moves, somebody took the real mouse, most likely to click elsewhere in
    /// the text, so the words from before are no longer in front of the cursor.
    fn check_mouse(&mut self, pointer: Vec2, wishes: &mut Vec<Wish>) {
        if self.brain.mode() != Mode::Typing {
            self.typing_at = None;
            return;
        }
        let was = *self.typing_at.get_or_insert(pointer);
        if was.distance(pointer) > tune::MOUSE_MOVED * self.place.zoom {
            self.typing_at = Some(pointer);
            let decision = self.brain.happened(News::OtherWindow);
            self.carry_out(decision, wishes);
        }
    }

    fn check_stillness(&mut self) {
        match self.stillness {
            Stillness::Known => return,
            Stillness::Wanted { at_us } => {
                // Time to put it down first.
                if self.now_us >= at_us {
                    self.motion.hold_still();
                    self.stillness = Stillness::Measuring;
                }
                return;
            }
            Stillness::Measuring => {}
        }
        let (text, mood) = match self.motion.hold_still_state() {
            HoldStillState::Idle | HoldStillState::Measuring => return,
            HoldStillState::Done => ("Done. The pointer should stay where it is now.", Mood::Typing),
            HoldStillState::Moved => (signs::MOVED, Mood::Warning),
        };
        self.stillness = Stillness::Known;
        self.say(text, mood);
    }

    /// Asks which screen the pointer is on, and how large it is now.
    fn find_screen(&mut self) {
        let Some(place) = (self.screens)(self.sender.pointer()) else { return };
        if self.place != place {
            self.place = place;
            self.board.wipe();
            self.when.changed(self.now_us);
        }
    }

    /// The light says the mode, or that the battery is nearly empty. Being
    /// off comes first, because then pressing does nothing.
    fn colour(&self, feel: Feel) -> Feel {
        let is_off = matches!(self.brain.mode(), Mode::Off(_));
        let low = self.active.and_then(|id| self.pads.get(&id)).is_some_and(Pad::is_low);
        match feel {
            Feel::Light(..) if self.rest.sleeps && self.settings.sleep_light => Feel::Light(0, 0, 0),
            Feel::Light(..) if is_off => feel,
            Feel::Light(..) if !self.settings.light => PLAIN_LIGHT,
            Feel::Light(..) if low => LOW_LIGHT,
            Feel::Light(..) | Feel::Tick | Feel::Buzz => feel,
        }
    }

    /// The light goes out when the controller lies on the table, and comes
    /// back when somebody picks it up.
    fn check_rest(&mut self, record: &PadRecord, wishes: &mut Vec<Wish>) {
        // Also when this was switched off while the light was asleep.
        if self.rest.changes(record) {
            let light = self.colour(self.brain.light());
            wishes.push(Wish::Feel(record.pad, light));
        }
    }

    /// Changes the light when the battery gets low, or is charged again.
    fn warn_with_light(&mut self, wishes: &mut Vec<Wish>) {
        let Some(id) = self.active else { return };
        let is = self.pads.get(&id).is_some_and(Pad::is_low);
        if std::mem::replace(&mut self.shows_low, is) != is {
            let light = self.colour(self.brain.light());
            wishes.push(Wish::Feel(id, light));
        }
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
            self.find_screen();
            self.choose_side();
        }
        if news == News::Locked(false) {
            // The pad may lie differently now, and be warmer or colder.
            self.motion = Motion::new();
        }
        let decision = self.brain.happened(news);
        self.carry_out(decision, wishes);
    }

    /// Puts the keyboard on the side of the screen that the pointer, and so
    /// most likely the text, is not on.
    fn choose_side(&mut self) {
        self.at_top = self.sender.pointer().y > self.place.all.middle().y;
    }

    fn carry_out(&mut self, mut decision: Decision, wishes: &mut Vec<Wish>) {
        // Only this side knows the other screens.
        for action in &mut decision.actions {
            if *action == Action::NextScreen {
                *action = Action::MoveTo(self.place.next.middle());
            }
        }
        let mode = self.brain.mode();
        for action in &decision.actions {
            // Anything else that types, clicks or opens may have changed what
            // is left of the dictated words. Then nothing is taken back.
            if matches!(action, Action::Down(_) | Action::Edit(_) | Action::Open(_) | Action::Window { .. }) {
                self.typed = None;
            }
            match action {
                Action::Scroll(_) => {
                    self.board.wipe();
                    self.when.scrolled(self.now_us);
                }
                Action::Down(key) => {
                    self.when.changed(self.now_us);
                    if matches!(key, PcKey::MouseLeft | PcKey::MouseRight) {
                        self.learned_us.get_or_insert(self.now_us);
                        self.knows = None;
                    }
                }
                Action::Up(_) => self.when.changed(self.now_us),
                Action::ReleaseAll => self.entered(mode),
                Action::Feel(feel) => {
                    let wanted = self.settings.rumble || matches!(feel, Feel::Light(..));
                    if let (Some(pad), true) = (self.active, wanted) {
                        wishes.push(Wish::Feel(pad, self.colour(*feel)));
                    }
                }
                Action::Window { .. } | Action::CloseWindow => {
                    // Everything in it is somewhere else now.
                    self.board.wipe();
                    self.when.changed(self.now_us);
                }
                Action::Open(which) => wishes.push(Wish::Open(*which)),
                Action::Menu(step) => wishes.push(Wish::Menu(*step)),
                Action::Edit(_) | Action::MoveBy(_) | Action::MoveTo(_) | Action::NextScreen => {}
            }
        }
        self.sender.carry_out(&decision.actions);
        wishes.extend(decision.ask.map(Wish::Ask));
        let (reads, refused) = (self.brain.reads(), self.brain.refused());
        if reads != std::mem::replace(&mut self.asked.0, reads) {
            wishes.push(Wish::Read);
        }
        if refused != std::mem::replace(&mut self.asked.1, refused) {
            self.say(signs::NO_COMMANDS, Mood::Warning);
        }
    }

    /// A mode has just begun.
    fn entered(&mut self, mode: Mode) {
        let was_quick = self.quick_since_us.take().is_some();
        match mode {
            Mode::Typing => self.choose_side(),
            Mode::Quick => self.quick_since_us = Some(self.now_us),
            // The line at the foot of the screen tells about these.
            Mode::Writing { .. } | Mode::Picking(_) | Mode::Carrying | Mode::Menu => {}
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
                self.say(signs::GAME, Mood::Off);
            }
            Mode::Off(OffReason::PadLost | OffReason::Locked) => {}
        }
    }
}

/// Dictated words that "scratch that" can take back.
#[derive(Clone, Copy, Debug)]
struct Typed {
    letters: usize,
    at_us: u64,
    program: u64,
    /// Where the pointer was. If it moved, the typing may go elsewhere now.
    pointer: Vec2,
}

/// Is the controller in somebody's hands?
#[derive(Clone, Copy, Debug, Default)]
struct Rest {
    before: Option<PadRecord>,
    since_us: Option<u64>,
    sleeps: bool,
}

impl Rest {
    /// True when it has just been put down for a while, or picked up.
    fn changes(&mut self, record: &PadRecord) -> bool {
        let before = self.before.replace(*record);
        let turns = record.motion.is_some_and(|m| m.gyro.length() > tune::PICKED_UP);
        let used = turns || before.is_none_or(|before| is_touched(record, &before));
        if used {
            self.since_us = None;
            return std::mem::take(&mut self.sleeps);
        }
        let since = *self.since_us.get_or_insert(record.time_us);
        let long = record.time_us.saturating_sub(since) >= tune::SLEEPS_AFTER_US;
        long && !std::mem::replace(&mut self.sleeps, true)
    }
}

/// What the window shows about learning.
pub fn learned(habits: &Habits) -> Learned {
    let practice = habits.practice();
    Learned {
        known: habits.known(),
        days: habits.days().iter().map(|d| (d.meant, d.first)).collect(),
        practice: (practice.meant, practice.first),
    }
}

/// Notices readings that come in with holes, as over a weak Bluetooth link.
#[derive(Clone, Copy, Debug, Default)]
struct Signal {
    of: Option<PadId>,
    last_us: Option<u64>,
    gaps: u32,
    counting_since_us: u64,
    quiet_until_us: u64,
}

impl Signal {
    /// True when it is time to say so.
    fn is_weak(&mut self, record: &PadRecord) -> bool {
        // Readings without motion may only be repeats of the last one.
        if record.motion.is_none() {
            return false;
        }
        let now_us = record.time_us;
        let gap_us = self.last_us.replace(now_us).map_or(0, |last| now_us.saturating_sub(last));
        if now_us.saturating_sub(self.counting_since_us) > reading::WEAK_WITHIN_US {
            self.counting_since_us = now_us;
            self.gaps = 0;
        }
        self.gaps += u32::from(gap_us >= reading::GAP_US);
        let weak = self.gaps >= reading::WEAK_GAPS && now_us >= self.quiet_until_us;
        if weak {
            self.gaps = 0;
            self.quiet_until_us = now_us + reading::WEAK_AGAIN_US;
        }
        weak
    }
}

impl Pad {
    fn is_low(&self) -> bool {
        self.battery.is_some_and(|(percent, charging)| !charging && percent <= LOW[1])
    }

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

#[cfg(test)]
mod chaos;
