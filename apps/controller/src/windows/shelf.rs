//! Everything that floats over other windows, each on a layer of its own.

use crate::panel::speak_button;
use crate::session::Show;
use crate::settings::Choices;
use brain::{Mode, OffReason, Row};
use desktop::Layer;
use model::tuning::showing as tune;
use model::{Area, Button, Vec2};
use screen::{AROUND, Float, Floating, LINE_ROOM, MenuView, Mood};
use std::error::Error;
use std::time::Instant;

/// Units between what the thin line is around and the line.
const GAP: f32 = 3.0;
/// Units between the edge of the screen and what floats.
const MARGIN: f32 = 24.0;

/// Where something floats.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Spot {
    /// In the middle, this far down: 0 is the top of the screen and 1 its
    /// bottom.
    Down(f32),
    /// With its corner here.
    Corner(Vec2),
    /// With its middle here.
    Middle(Vec2),
}

impl Spot {
    fn corner(self, size: Vec2, free: Area, zoom: f32) -> Vec2 {
        match self {
            Self::Down(share) => {
                // The picture has room for its shadow, which may go past the
                // margin.
                let margin = (MARGIN - AROUND) * zoom;
                let room = free.size() - size - Vec2::new(2.0 * margin, 2.0 * margin);
                free.min + Vec2::new(margin + room.x * 0.5, margin + room.y * share)
            }
            Self::Corner(at) => at,
            Self::Middle(at) => at - size * 0.5,
        }
    }
}

/// What a layer should show, or `None` for nothing.
type Wanted = Option<(Float, Spot)>;

/// One layer, with its picture.
struct Slot {
    floating: Floating,
    layer: Layer,
    shown: Option<Float>,
    spot: Spot,
    zoom: f32,
    free: Area,
}

impl Slot {
    fn new() -> Result<Self, Box<dyn Error>> {
        Ok(Self {
            floating: Floating::new()?,
            layer: Layer::new()?,
            shown: None,
            spot: Spot::Down(0.0),
            zoom: 1.0,
            free: Area::default(),
        })
    }

    /// Draws it if anything has changed or is on its way. False when it had
    /// something to show and that is over.
    fn follow(&mut self, now_s: f64, calm: bool, wanted: Wanted, zoom: f32, free: Area) -> bool {
        let (float, spot) = match wanted {
            Some((float, spot)) => (Some(float), spot),
            None => (None, self.spot),
        };
        if float.is_none() && self.shown.is_none() && !self.layer.is_shown() {
            return true;
        }
        // What leaves stays where it was.
        let sized = float.is_some() && self.zoom != zoom;
        let placed = float.is_some() && (self.spot, self.free) != (spot, free);
        if float.is_some() {
            (self.spot, self.zoom, self.free) = (spot, zoom, free);
        }
        if float.is_some() && self.shown == float && !sized && !self.floating.is_moving() {
            if placed {
                self.layer.move_to(self.corner());
            }
            return true;
        }
        let there = self.floating.draw(now_s, calm, self.zoom, float.as_ref());
        self.shown = float;
        if !there {
            self.layer.hide();
            return false;
        }
        let (width, height) = self.floating.canvas().size();
        let (corner, canvas) = (self.corner(), self.floating.canvas());
        if self.layer.show(corner, width, height, |to| to.copy_from_slice(canvas.pixels())).is_err() {
            // Out of memory for pictures. The controller works without them.
            self.layer.hide();
        }
        true
    }

    fn corner(&self) -> Vec2 {
        let (width, height) = self.floating.canvas().size();
        self.spot.corner(Vec2::new(width as f32, height as f32), self.free, self.zoom)
    }

    /// Waits for another picture.
    const fn is_moving(&self) -> bool {
        // What has left is not looked at any more, and stays as it was.
        if self.shown.is_some() { self.floating.is_moving() } else { self.layer.is_shown() }
    }
}

/// All of them.
pub struct Shelf {
    keyboard: Slot,
    sign: Slot,
    wheel: Slot,
    menu: Slot,
    bar: Slot,
    line: Slot,
    next: Slot,
    ring: Slot,
    dot: Slot,
    began: Instant,
    searches: u32,
    searching: bool,
    last: Option<Show>,
}

impl Shelf {
    pub fn new() -> Result<Self, Box<dyn Error>> {
        Ok(Self {
            keyboard: Slot::new()?,
            sign: Slot::new()?,
            wheel: Slot::new()?,
            menu: Slot::new()?,
            bar: Slot::new()?,
            line: Slot::new()?,
            next: Slot::new()?,
            ring: Slot::new()?,
            dot: Slot::new()?,
            began: Instant::now(),
            searches: 0,
            searching: false,
            last: None,
        })
    }

    /// What was shown last.
    pub const fn last(&self) -> Option<&Show> {
        self.last.as_ref()
    }

    pub fn mode(&self) -> Mode {
        self.last.as_ref().map_or(Mode::Off(OffReason::PadLost), |s| s.mode)
    }

    /// The session has something new to show.
    pub fn put(&mut self, now: Show) {
        if std::mem::replace(&mut self.searches, now.searches) != now.searches {
            self.searching = true;
            self.ring.floating.again();
        }
        self.last = Some(now);
    }

    /// Something is on its way, so the next picture is due soon.
    pub fn is_moving(&self) -> bool {
        let all = [
            &self.keyboard,
            &self.sign,
            &self.wheel,
            &self.menu,
            &self.bar,
            &self.line,
            &self.next,
            &self.ring,
            &self.dot,
        ];
        self.searching || all.into_iter().any(Slot::is_moving)
    }

    /// Draws what has changed.
    pub fn draw(&mut self, calm: bool, speaking: &Says<'_>, choices: &Choices, menu: Option<MenuView>) {
        let Some(now) = self.last.take() else { return };
        let (zoom, free) = (now.place.zoom, now.place.free);
        let now_s = self.began.elapsed().as_secs_f64();
        let keyboard = now.keyboard.as_ref().map(|view| {
            let screen = free.size().x / zoom;
            let wide = (screen * tune::KEYBOARD_SHARE).max(tune::KEYBOARD_LEAST.min(screen));
            let spot = Spot::Down(if now.at_top { 0.0 } else { 1.0 });
            (Float::Keyboard(Box::new(view.clone()), now.names, wide), spot)
        });
        let sign = now.sign.as_ref().map(|(text, mood)| {
            // Never where the keyboard or the bar is.
            let top = !now.at_top || has_bar(now.mode);
            (Float::Sign(text.clone(), *mood), Spot::Down(if top { 0.0 } else { 1.0 }))
        });
        let wheel = now.quick.then_some((Float::Wheel(now.slices, now.names, now.slice), Spot::Down(0.5)));
        // Made last, so it is in front of the rest.
        let menu = menu.map(|view| (Float::Menu(Box::new(view), now.names), Spot::Down(0.5)));
        let bar = bar(&now, speaking, choices).map(|float| (float, Spot::Down(1.0)));
        let around = |area: Area, float: fn(f32, f32) -> Float| {
            let size = area.size() * (1.0 / zoom) + Vec2::new(2.0 * GAP, 2.0 * GAP);
            let out = (GAP + LINE_ROOM) * zoom;
            (float(size.x, size.y), Spot::Corner(area.min - Vec2::new(out, out)))
        };
        let line = now.aim.map(|area| around(area, Float::Frame));
        let next = now.next.map(|area| around(area, Float::Next));
        let ring = now.pointer.filter(|_| self.searching).map(|at| (Float::Found, Spot::Middle(at)));
        let dot = now.pointer.filter(|_| now.laser).map(|at| (Float::Laser, Spot::Middle(at)));
        self.keyboard.follow(now_s, calm, keyboard, zoom, free);
        self.sign.follow(now_s, calm, sign, zoom, free);
        self.wheel.follow(now_s, calm, wheel, zoom, free);
        self.menu.follow(now_s, calm, menu, zoom, free);
        self.bar.follow(now_s, calm, bar, zoom, free);
        self.line.follow(now_s, calm, line, zoom, free);
        self.next.follow(now_s, calm, next, zoom, free);
        let missed = ring.is_none();
        self.searching &= self.ring.follow(now_s, calm, ring, zoom, free) && !missed;
        self.dot.follow(now_s, calm, dot, zoom, free);
        self.last = Some(now);
    }
}

/// Gives the line about speaking, for the name of the button that does it.
pub type Says<'a> = dyn Fn(&'static str) -> (String, Mood) + 'a;

/// The line at the foot of the screen for what lasts longer than a moment.
fn bar(now: &Show, speaking: &Says<'_>, choices: &Choices) -> Option<Float> {
    let of = |button| now.names.of(button);
    let (text, mood, hints) = match now.mode {
        Mode::Writing { listening } if now.commanding => {
            let asks = choices.usual.brain.layout.each().find(|(_, does)| *does == brain::Does::SayCommand);
            let button = asks.map_or("Its button", |(button, _)| of(button));
            let (text, mood) = speaking(button);
            let close = if listening { "throw away" } else { "close" };
            let hints = vec![(button, if listening { "stop" } else { "speak" }), (of(Button::Right), close)];
            (text, mood, hints)
        }
        Mode::Writing { listening } => {
            let button = speak_button(choices).unwrap_or(Button::Top);
            let (text, mood) = speaking(of(button));
            let close = if listening && choices.usual.brain.own_voice { "throw away" } else { "close" };
            let hints = vec![
                (of(button), if listening { "stop" } else { "speak" }),
                (of(Button::Left), "erase"),
                (of(Button::R1), "enter"),
                (of(Button::Right), close),
            ];
            (text, mood, hints)
        }
        Mode::Picking(row) => {
            let text = match row {
                Row::Windows => "Your open windows",
                Row::Taskbar => "The taskbar",
            };
            let hints = vec![
                ("Stick or arrows", "choose"),
                (of(Button::Bottom), "open"),
                (of(Button::Right), "close"),
            ];
            (text.to_owned(), Mood::Quick, hints)
        }
        Mode::Carrying => {
            let hints = vec![("Right stick", "move"), ("Left stick", "size"), (of(Button::Bottom), "done")];
            ("Moving this window".to_owned(), Mood::Quick, hints)
        }
        Mode::Off(_) | Mode::Moving | Mode::Typing | Mode::Quick | Mode::Menu => return None,
    };
    Some(Float::Bar(text, mood, hints))
}

/// These modes have a line at the bottom of the screen.
const fn has_bar(mode: Mode) -> bool {
    matches!(mode, Mode::Writing { .. } | Mode::Picking(_) | Mode::Carrying)
}
