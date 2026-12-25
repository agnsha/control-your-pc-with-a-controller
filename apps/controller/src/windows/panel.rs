//! The app's own window: what is shown in it, and what a click in it means.

use crate::session::{Place, Show};
use crate::settings::{Choices, SPEEDS};
use brain::{Does, Mode, OffReason};
use desktop::{PanelKey, PanelWindow, Used};
use model::{Area, Button, Link, TargetKind, Vec2};
use screen::{
    ButtonNames, Control, Hit, PANEL, Page, Panel, PanelPainter, Shown, Slide, Switch, along_slider,
};
use std::error::Error;
use std::sync::Arc;
use std::time::{Duration, Instant};
use targets::OwnWindow;

/// Between two pictures of the window. Often enough to look alive.
const PICTURE_EVERY: Duration = Duration::from_millis(33);

/// What the rest of the app has to do after a click.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wanted {
    /// The controller on or off.
    OnOff,
    /// The choices have changed. True when they should also be written down.
    Choices(bool),
    /// Starting with Windows, or no longer.
    AutoStart,
    /// Forget what was learned.
    Forget,
    /// Measure the resting controller.
    HoldStill,
    /// Windows' settings for speaking.
    Speech,
    /// The settings file.
    File,
    /// The window has just been closed.
    Closed,
}

/// Facts from elsewhere that the window shows.
#[derive(Clone, Debug, Default)]
pub struct Facts {
    /// Starts with Windows.
    pub auto_start: bool,
    /// Something was learned.
    pub learned: bool,
    /// About speaking, and whether the person has to do something.
    pub speech: (String, bool),
    /// The program that was in front before this window.
    pub program: String,
}

pub struct OwnPanel {
    window: PanelWindow,
    painter: PanelPainter,
    own: Arc<OwnWindow>,
    page: Page,
    program: Option<String>,
    choosing: Option<Button>,
    over: Option<Control>,
    focus: Option<Control>,
    /// What the mouse button went down on.
    held: Option<Control>,
    tile: Option<usize>,
    hits: Vec<Hit>,
    shown: Option<Panel>,
    drawn: Instant,
    waits: bool,
}

impl OwnPanel {
    pub fn new(title: &str, icon: &[u32], own: Arc<OwnWindow>) -> Result<Self, Box<dyn Error>> {
        Ok(Self {
            window: PanelWindow::new(title, icon)?,
            painter: PanelPainter::new()?,
            own,
            page: Page::default(),
            program: None,
            choosing: None,
            over: None,
            focus: None,
            held: None,
            tile: None,
            hits: Vec::new(),
            shown: None,
            drawn: Instant::now(),
            waits: false,
        })
    }

    pub fn is_open(&self) -> bool {
        self.window.is_open()
    }

    pub fn is_in_front(&self) -> bool {
        self.window.is_in_front()
    }

    /// How Windows calls it.
    pub fn id(&self) -> usize {
        self.window.id()
    }

    /// A picture is due that was held back to spare the PC.
    pub const fn waits(&self) -> bool {
        self.waits
    }

    /// Opens it on this screen, smaller if the screen is.
    pub fn open(&mut self, place: Place) {
        let room = place.free.size();
        let zoom = place.zoom.min(room.x * 0.96 / PANEL.0).min(room.y * 0.92 / PANEL.1);
        let size = |units: f32| (units * zoom).round().max(1.0) as u32;
        self.window.open(place.free, size(PANEL.0), size(PANEL.1), place.zoom);
        self.shown = None;
    }

    /// Draws it again if anything in it has changed.
    pub fn refresh(&mut self, choices: &Choices, now: Option<&Show>, facts: &Facts) {
        if !self.window.is_open() {
            self.waits = false;
            self.own.is_gone();
            return;
        }
        let panel = self.describe(choices, now, facts);
        if self.shown.as_ref() == Some(&panel) {
            self.waits = false;
            return;
        }
        self.waits = self.shown.is_some() && self.drawn.elapsed() < PICTURE_EVERY;
        if self.waits {
            return;
        }
        let (width, height) = self.window.size();
        self.hits = self.painter.draw(width, height, &panel);
        self.drawn = Instant::now();
        if self.window.show(|to| self.painter.canvas().copy_to(to)).is_err() {
            // Out of memory for pictures. The controller works without them.
        }
        self.shown = Some(panel);
        self.tell_places();
    }

    /// Lets the pointer lock on to what is in this window.
    fn tell_places(&self) {
        let corner = self.window.corner();
        let there = |a: Area| Area { min: a.min + corner, max: a.max + corner };
        let things = self.hits.iter().map(|hit| (there(hit.area), TargetKind::Click)).collect();
        self.own.shows(self.window.id(), things);
    }

    /// Programs to choose from: those with settings of their own, and the one
    /// that was in front last.
    fn programs(choices: &Choices, facts: &Facts) -> Vec<String> {
        let mut all: Vec<String> = Vec::new();
        if !facts.program.is_empty() {
            all.push(facts.program.clone());
        }
        all.extend(choices.programs.keys().filter(|name| **name != facts.program).cloned());
        all
    }

    fn describe(&self, choices: &Choices, now: Option<&Show>, facts: &Facts) -> Panel {
        let settings = &choices.usual;
        let mode = now.map_or(Mode::Off(OffReason::PadLost), |n| n.mode);
        let programs = Self::programs(choices, facts);
        let program = self.program.as_ref().and_then(|p| programs.iter().position(|name| name == p));
        let whose = program.and_then(|i| programs.get(i)).map_or("", String::as_str);
        let layout = choices.within(whose, false).brain.layout;
        let brain = &settings.brain;
        let switches = [
            (Switch::LockOn, brain.lock_on),
            (Switch::Frame, settings.frame),
            (Switch::Swipes, brain.swipes),
            (Switch::Wheel, brain.wheel),
            (Switch::Gestures, brain.gestures),
            (Switch::Light, settings.light),
            (Switch::Rumble, settings.rumble),
            (Switch::Games, settings.leave_games_alone),
            (Switch::Video, settings.video),
            (Switch::AutoStart, facts.auto_start),
        ];
        let times = |value: f32| {
            // 1 is in the middle, so slower and faster have the same room.
            let share = (value / SPEEDS.start()).ln() / (SPEEDS.end() / SPEEDS.start()).ln();
            (share, format!("{}x", (value * 100.0).round() / 100.0))
        };
        let slide = |slide, (share, says)| (slide, share, says);
        Panel {
            page: self.page,
            names: now
                .filter(|n| n.device.is_some())
                .map_or(ButtonNames(model::PadFamily::DualShock4), |n| n.names),
            pad: now.map(pad_of).unwrap_or_default(),
            on: !matches!(mode, Mode::Off(_)),
            why_off: match mode {
                Mode::Off(OffReason::Game) => Some("Left to the game"),
                Mode::Off(OffReason::PadLost) => Some("Waiting for a controller"),
                Mode::Off(OffReason::Locked) => Some("The PC is locked"),
                Mode::Off(OffReason::Person)
                | Mode::Moving
                | Mode::Typing
                | Mode::Quick
                | Mode::Writing { .. }
                | Mode::Picking(_) => None,
            },
            layout: layout.each().collect(),
            programs: programs.iter().map(|name| pretty(name)).collect(),
            program,
            choosing: self.choosing,
            switches: switches.into_iter().filter_map(|(s, on)| on.then_some(s)).collect(),
            slides: vec![
                slide(
                    Slide::Stickiness,
                    (brain.stickiness, format!("{} %", (brain.stickiness * 100.0).round())),
                ),
                slide(Slide::Reach, times(brain.reach)),
                slide(Slide::Swipe, times(brain.swipe_speed)),
                slide(Slide::Pointer, times(brain.pointer_speed)),
                slide(Slide::Scroll, times(brain.scroll_speed)),
            ],
            learned: "It learns where you go".into(),
            can_forget: facts.learned,
            speech: facts.speech.0.clone(),
            speech_needs: facts.speech.1,
            tile: self.tile,
            over: self.held.or(self.over),
            focus: self.focus,
            version: format!("Version {}", env!("CARGO_PKG_VERSION")),
        }
    }

    fn at(&self, x: i32, y: i32) -> Option<Control> {
        let at = Vec2::new(x as f32, y as f32);
        self.hits.iter().find(|hit| hit.area.contains(at)).map(|hit| hit.control)
    }

    /// Takes in what the person does with the window.
    pub fn used(&mut self, how: Used, choices: &mut Choices, facts: &Facts) -> Option<Wanted> {
        match how {
            Used::Over(x, y) => {
                self.over = self.at(x, y);
                if let Some(Control::Slide(slide)) = self.held {
                    self.drag(slide, x, choices);
                    return Some(Wanted::Choices(false));
                }
                None
            }
            Used::Away => {
                self.over = None;
                None
            }
            Used::Down(x, y) => {
                self.focus = None;
                self.held = self.at(x, y);
                let Some(Control::Slide(slide)) = self.held else { return None };
                self.drag(slide, x, choices);
                Some(Wanted::Choices(false))
            }
            Used::Up(x, y) => {
                let held = self.held.take()?;
                if let Control::Slide(_) = held {
                    return Some(Wanted::Choices(true));
                }
                // Like everywhere else, moving off before letting go is a no.
                (self.at(x, y) == Some(held)).then(|| self.press(held, choices, facts)).flatten()
            }
            Used::Key(key) => self.key(key, choices, facts),
            Used::Closed => {
                (self.choosing, self.over, self.held, self.focus) = (None, None, None, None);
                self.own.is_gone();
                Some(Wanted::Closed)
            }
            Used::Placed => {
                if self.window.is_open() {
                    self.tell_places();
                }
                None
            }
        }
    }

    fn drag(&self, slide: Slide, x: i32, choices: &mut Choices) {
        let hit = self.hits.iter().find(|hit| hit.control == Control::Slide(slide));
        if let Some(hit) = hit {
            set_slide(slide, along_slider(hit.area, x as f32), choices);
        }
    }

    fn key(&mut self, key: PanelKey, choices: &mut Choices, facts: &Facts) -> Option<Wanted> {
        let place = self.focus.and_then(|f| self.hits.iter().position(|hit| hit.control == f));
        let step = |by: usize| {
            let next = place.map_or(0, |i| (i + by) % self.hits.len().max(1));
            self.hits.get(next).map(|hit| hit.control)
        };
        match key {
            PanelKey::Next => self.focus = step(1),
            PanelKey::Before => self.focus = step(self.hits.len().saturating_sub(1)),
            PanelKey::Less | PanelKey::More => {
                let Some(Control::Slide(slide)) = self.focus else { return None };
                let share = self.shown.as_ref()?.slides.iter().find(|(s, ..)| *s == slide)?.1;
                let by = if key == PanelKey::More { 0.05 } else { -0.05 };
                set_slide(slide, (share + by).clamp(0.0, 1.0), choices);
                return Some(Wanted::Choices(true));
            }
            PanelKey::Press => return self.focus.and_then(|control| self.press(control, choices, facts)),
            PanelKey::Escape => self.choosing = None,
        }
        None
    }

    fn press(&mut self, control: Control, choices: &mut Choices, facts: &Facts) -> Option<Wanted> {
        match control {
            Control::Page(page) => (self.page, self.choosing) = (page, None),
            Control::OnOff => return Some(Wanted::OnOff),
            Control::Switch(Switch::AutoStart) => return Some(Wanted::AutoStart),
            Control::Switch(switch) => {
                flip(switch, choices);
                return Some(Wanted::Choices(true));
            }
            Control::Button(button) => self.choosing = Some(button),
            Control::Does(does) => {
                let button = self.choosing.take()?;
                choices.set_button(self.program.as_deref(), button, does);
                return Some(Wanted::Choices(true));
            }
            Control::Program(which) => {
                self.program = which.and_then(|i| Self::programs(choices, facts).get(i).cloned());
            }
            Control::Cancel => self.choosing = None,
            Control::Tile(i) => self.tile = Some(i),
            Control::Forget => return Some(Wanted::Forget),
            Control::HoldStill => return Some(Wanted::HoldStill),
            Control::Speech => return Some(Wanted::Speech),
            Control::File => return Some(Wanted::File),
            Control::Slide(_) => {}
        }
        None
    }
}

fn flip(switch: Switch, choices: &mut Choices) {
    let settings = &mut choices.usual;
    let brain = &mut settings.brain;
    match switch {
        Switch::LockOn => brain.lock_on ^= true,
        Switch::Frame => settings.frame ^= true,
        Switch::Swipes => brain.swipes ^= true,
        Switch::Wheel => brain.wheel ^= true,
        Switch::Gestures => brain.gestures ^= true,
        Switch::Light => settings.light ^= true,
        Switch::Rumble => settings.rumble ^= true,
        Switch::Games => settings.leave_games_alone ^= true,
        Switch::Video => settings.video ^= true,
        Switch::AutoStart => {}
    }
}

fn set_slide(slide: Slide, share: f32, choices: &mut Choices) {
    let times = || {
        let value = SPEEDS.start() * (SPEEDS.end() / SPEEDS.start()).powf(share);
        // The usual value is easy to find again.
        let value = if (0.95..=1.05).contains(&value) { 1.0 } else { (value * 20.0).round() / 20.0 };
        value.clamp(*SPEEDS.start(), *SPEEDS.end())
    };
    let brain = &mut choices.usual.brain;
    match slide {
        Slide::Stickiness => brain.stickiness = (share * 100.0).round() / 100.0,
        Slide::Reach => brain.reach = times(),
        Slide::Swipe => brain.swipe_speed = times(),
        Slide::Pointer => brain.pointer_speed = times(),
        Slide::Scroll => brain.scroll_speed = times(),
    }
}

fn pad_of(now: &Show) -> Shown {
    let Some(device) = &now.device else { return Shown::default() };
    let link = match device.link {
        Link::Cable => "Cable",
        Link::Wireless => "Wireless",
        Link::Unknown => "Connected",
    };
    let (battery, low) = match device.battery {
        Some((percent, true)) => (format!(", charging, {percent} percent"), false),
        Some((percent, false)) => (format!(", battery {percent} percent"), percent <= 20),
        None => (String::new(), false),
    };
    let live = now.live.unwrap_or_default();
    Shown {
        name: Some(device.name.clone()),
        detail: format!("{link}{battery}"),
        low,
        buttons: live.buttons,
        sticks: live.sticks,
        triggers: live.triggers,
        touches: live.touches,
    }
}

/// `chrome.exe` as people know it.
fn pretty(file: &str) -> String {
    let name = file.strip_suffix(".exe").unwrap_or(file);
    let known = [
        ("msedge", "Edge"),
        ("vlc", "VLC"),
        ("explorer", "File Explorer"),
        ("winword", "Word"),
        ("powerpnt", "PowerPoint"),
        ("code", "VS Code"),
        ("applicationframehost", "Store apps"),
    ];
    if let Some((_, name)) = known.into_iter().find(|(file, _)| *file == name) {
        return name.to_owned();
    }
    let mut letters = name.chars();
    let short: String =
        letters.next().into_iter().flat_map(char::to_uppercase).chain(letters).take(18).collect();
    short
}

/// The button that starts speaking, if any does.
pub fn speak_button(choices: &Choices) -> Option<Button> {
    choices.usual.brain.layout.each().find_map(|(button, does)| (does == Does::Speak).then_some(button))
}
