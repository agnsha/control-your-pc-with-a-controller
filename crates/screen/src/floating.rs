//! Pictures that float over other windows: signs, the wheel, the thin line
//! where the pointer lands, the laser dot, the keyboard, and the icon.
//!
//! Each of them comes and goes by itself, so each has a picture of its own.
//! They are always dark, because nobody knows what is below them.

use crate::ButtonNames;
use crate::canvas::{Align, Canvas, Moved};
use crate::keyboard::{self, PICKS};
use crate::motion::{Motion, id};
use crate::sheets::slice_place;
use crate::theme::{self as t, DARK, Ink};
use crate::window::does_icon;
use brain::{Does, View};
use model::{Area, Button, Vec2};

const fn at(x: f32, y: f32) -> Vec2 {
    Vec2::new(x, y)
}

/// What a sign is about, shown as a colour. The light on the controller has
/// the same ones.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mood {
    /// Moving the pointer.
    Moving,
    /// Typing.
    Typing,
    /// Quick actions.
    Quick,
    /// Nothing is sent.
    Off,
    /// Something needs attention.
    Warning,
}

impl Mood {
    const fn ink(self) -> Ink {
        match self {
            Self::Moving => DARK.accent,
            Self::Typing => DARK.good,
            Self::Quick | Self::Warning => DARK.amber,
            Self::Off => DARK.wrong,
        }
    }
}

/// One thing in the quick menu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MenuItem {
    /// An open window: its title, and the number that Windows knows it by.
    Window(String, usize),
    /// A program in the Start menu, by name.
    Program(String),
    /// Something that a button can do.
    Action(Does),
}

impl MenuItem {
    /// The words for it.
    #[must_use]
    pub fn name(&self) -> &str {
        match self {
            Self::Window(name, _) | Self::Program(name) => name,
            Self::Action(does) => does.name(),
        }
    }

    const fn icon(&self) -> &'static str {
        match self {
            Self::Window(..) => "app-window",
            Self::Program(_) => "rocket",
            Self::Action(does) => does_icon(*does),
        }
    }
}

/// The part of the quick menu that is on the screen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuView {
    /// The group, and the ones that L1 and R1 go to.
    pub groups: [&'static str; 3],
    /// At most `MENU_ROWS` rows of two.
    pub items: Vec<MenuItem>,
    /// Which of them is chosen.
    pub chosen: usize,
    /// Where the chosen one is in the whole group, from 1, and how many
    /// there are.
    pub place: (usize, usize),
}

/// Rows of the quick menu that are seen at once, two things in each.
pub const MENU_ROWS: usize = 7;

/// What can float.
#[derive(Clone, Debug, PartialEq)]
pub enum Float {
    /// One line, or two if it is long.
    Sign(String, Mood),
    /// Words, and buttons with what they do.
    Bar(String, Mood, Vec<(&'static str, &'static str)>),
    /// The quick wheel, and the slice that is chosen.
    Wheel([Does; 8], ButtonNames, Option<usize>),
    /// A thin line around something this many units wide and high.
    Frame(f32, f32),
    /// The same, fainter still, around what probably comes next.
    Next(f32, f32),
    /// A ring that closes in on the pointer.
    Found,
    /// The dot of light on the pointer.
    Laser,
    /// The app's own keyboard, this many units wide.
    Keyboard(Box<View>, ButtonNames, f32),
    /// The quick menu.
    Menu(Box<MenuView>, ButtonNames),
}

/// Space around a picture for its shadow and its way in.
pub const AROUND: f32 = 26.0;
/// The keyboard is laid out this wide.
const KEYBOARD: f32 = 900.0;
const EDGE: f32 = 18.0;
const HINT: f32 = 36.0;
/// Seconds that the ring takes to close in, and to go.
const FINDS: f32 = 0.42;
const FOUND: f32 = 0.9;

/// One thing that floats.
#[derive(Debug)]
pub struct Floating {
    canvas: Canvas,
    motion: Motion,
    last: Option<Float>,
    /// Another one of the same kind begins anew.
    nth: usize,
}

impl Floating {
    /// Prepares the fonts.
    ///
    /// # Errors
    /// If a font inside the app is damaged.
    pub fn new() -> Result<Self, &'static str> {
        Ok(Self { canvas: Canvas::new()?, motion: Motion::default(), last: None, nth: 0 })
    }

    /// The picture that was drawn last.
    #[must_use]
    pub const fn canvas(&self) -> &Canvas {
        &self.canvas
    }

    /// It is on its way in or out, so another picture is wanted soon.
    #[must_use]
    pub const fn is_moving(&self) -> bool {
        self.motion.is_busy()
    }

    /// Begins its way in again, as for a second search.
    pub const fn again(&mut self) {
        self.nth = self.nth.wrapping_add(1);
    }

    /// Draws what should float now. With `None` the last one fades away.
    /// False when there is nothing left to see.
    pub fn draw(&mut self, now_s: f64, calm: bool, zoom: f32, what: Option<&Float>) -> bool {
        self.motion.calm = calm;
        self.motion.begin(now_s);
        if let Some(what) = what {
            // A new place for the line is a new line.
            if matches!(what, Float::Frame(..) | Float::Next(..))
                && self.last.is_some()
                && self.last.as_ref() != Some(what)
            {
                self.nth = self.nth.wrapping_add(1);
            }
            self.last = Some(what.clone());
        }
        let Some(shown) = self.last.clone() else { return false };
        let there = self.motion.appear(id("float", self.nth), what.is_some(), 0.0);
        // A guess that no longer holds is gone at once.
        let is_guess = matches!(shown, Float::Next(..));
        if what.is_none() && (is_guess || there < 0.02) {
            self.last = None;
            self.nth = self.nth.wrapping_add(usize::from(is_guess));
            return false;
        }
        match &shown {
            Float::Sign(text, mood) => self.sign(text, *mood, zoom, there),
            Float::Bar(text, mood, hints) => self.bar(text, *mood, hints, zoom, there),
            Float::Wheel(slices, names, chosen) => self.wheel(slices, *names, *chosen, zoom, there),
            Float::Frame(wide, high) => self.frame(at(*wide, *high), zoom, there, LINE_SEEN),
            Float::Next(wide, high) => self.frame(at(*wide, *high), zoom, there, NEXT_SEEN),
            Float::Found => return self.found(zoom),
            Float::Laser => self.laser(zoom, there),
            Float::Keyboard(view, names, width) => self.keys(view, *names, *width, zoom, there),
            Float::Menu(view, names) => self.menu(view, *names, zoom, there),
        }
        true
    }

    fn begin(&mut self, size: Vec2, zoom: f32) {
        let pixels = |units: f32| (units * zoom).ceil().clamp(1.0, 8_000.0) as u32;
        self.canvas.begin(zoom, pixels(size.x), pixels(size.y));
    }

    fn end(&mut self) {
        self.canvas.finish(DARK.back.fade(0.0));
    }

    /// Something that comes in from below, or fades only.
    fn coming(&mut self, middle: Vec2, there: f32, by: f32) {
        let (zoom, by) =
            if self.motion.calm { (1.0, 0.0) } else { (0.96 + 0.04 * there, by * (1.0 - there)) };
        self.canvas.go(Moved { zoom, about: middle, by: at(0.0, by), fade: there });
    }

    fn plate(&mut self, area: Area, radius: f32) {
        self.canvas.shadow(area, radius, 20.0, 6.0, DARK.shadow);
        self.canvas.fill(area, radius, DARK.side.fade(0.95));
        self.canvas.edge(area, radius, 1.0, DARK.shine);
    }

    fn sign(&mut self, text: &str, mood: Mood, zoom: f32, there: f32) {
        let lines = self.canvas.wrap(text, 520.0, t::NAME);
        let widest = lines.iter().map(|line| self.canvas.width(line, t::NAME)).fold(0.0, f32::max);
        let high = 22.0 * lines.len() as f32 + 22.0;
        // The plate grows to fit new words. They are there at once.
        let wide = self.motion.glide(id("sign wide", self.nth), widest + 66.0);
        let whole = at(wide.max(widest + 66.0) + 2.0 * AROUND, high + 2.0 * AROUND);
        self.begin(whole, zoom);
        let middle = whole * 0.5;
        self.coming(middle, there, 10.0);
        let half = at(wide / 2.0, high / 2.0);
        self.plate(Area { min: middle - half, max: middle + half }, high.min(44.0) / 2.0);
        let left = middle.x - (widest + 66.0) / 2.0;
        self.canvas.dot(at(left + 26.0, middle.y), 5.0, mood.ink());
        let top = middle.y - high / 2.0 + 11.0;
        for (i, line) in lines.iter().enumerate() {
            let place = at(left + 42.0, top + 16.0 + 22.0 * i as f32);
            self.canvas.text(line, place, t::NAME, Align::Left, DARK.text);
        }
        self.end();
    }

    fn bar(&mut self, says: &str, mood: Mood, hints: &[(&str, &str)], zoom: f32, there: f32) {
        let c = &self.canvas;
        let parts: Vec<(f32, f32)> =
            hints.iter().map(|(b, does)| (c.width(b, t::LABEL) + 16.0, c.width(does, t::SMALL))).collect();
        let hints_wide = parts.iter().map(|(a, b)| a + b + 28.0).sum::<f32>() - 20.0;
        let says_wide = c.width(says, t::NAME) + 22.0;
        let (wide, high) = (hints_wide.max(says_wide) + 52.0, 90.0);
        let whole = at(wide + 2.0 * AROUND, high + 2.0 * AROUND);
        self.begin(whole, zoom);
        let middle = whole * 0.5;
        self.coming(middle, there, 12.0);
        let half = at(wide / 2.0, high / 2.0);
        self.plate(Area { min: middle - half, max: middle + half }, 24.0);
        let left = middle.x - says_wide / 2.0;
        let y = middle.y - 18.0;
        if mood == Mood::Typing && !self.motion.calm && self.motion.since(id("listens", self.nth)) < 4.0 {
            // Three lines that dance a little when it begins to listen.
            self.motion.keep_going();
            let now = self.motion.now_s() as f32;
            for i in 0..3 {
                let tall = 5.0 + 5.0 * (now * 7.0 + i as f32 * 1.4).sin().abs();
                let x = left + i as f32 * 5.0;
                self.canvas.glide(Area::new(x, y - tall / 2.0, x + 3.0, y + tall / 2.0), 1.5, mood.ink());
            }
        } else {
            self.canvas.dot(at(left + 6.0, y), 5.0, mood.ink());
        }
        self.canvas.text(says, at(left + 22.0, y + 5.0), t::NAME, Align::Left, DARK.text);
        let (mut x, y) = (middle.x - hints_wide / 2.0, middle.y + 20.0);
        for ((button, does), (a, b)) in hints.iter().zip(parts) {
            let key = Area::new(x, y - 11.0, x + a, y + 11.0);
            self.canvas.fill(key, 7.0, DARK.raised);
            self.canvas.text(button, key.middle() + at(0.0, 4.5), t::LABEL, Align::Center, DARK.text);
            self.canvas.text(does, at(x + a + 8.0, y + 4.5), t::SMALL, Align::Left, DARK.soft);
            x += a + b + 28.0;
        }
        self.end();
    }

    fn wheel(
        &mut self,
        slices: &[Does; 8],
        names: ButtonNames,
        chosen: Option<usize>,
        zoom: f32,
        there: f32,
    ) {
        const FAR: f32 = 138.0;
        let whole = at(440.0 + 2.0 * AROUND, 474.0 + 2.0 * AROUND);
        self.begin(whole, zoom);
        let middle = at(whole.x / 2.0, AROUND + 200.0);
        self.coming(middle, there, 0.0);
        let disc = at(196.0, 196.0);
        self.plate(Area { min: middle - disc, max: middle + disc }, 196.0);
        for (i, does) in slices.iter().enumerate() {
            let on = self.motion.fade(id("wheel", i), chosen == Some(i));
            let grow = if self.motion.calm { 0.0 } else { on * 5.0 };
            let place = middle + slice_place(i, FAR);
            self.canvas.dot(place, 33.0 + grow, DARK.raised.mix(DARK.accent, on));
            self.canvas.icon(does_icon(*does), place, 24.0, DARK.soft.mix(DARK.on_accent, on));
        }
        let (says, under) = match chosen.and_then(|i| slices.get(i)) {
            Some(does) => (does.name(), format!("Let go of {}", names.of(Button::L1))),
            None => ("Quick wheel", "Right stick".to_owned()),
        };
        let lines = self.canvas.wrap(says, 134.0, t::STRONG);
        let top = middle.y - 6.0 - 9.0 * lines.len() as f32 + 9.0;
        for (i, line) in lines.iter().enumerate() {
            self.canvas.text(line, at(middle.x, top + 18.0 * i as f32), t::STRONG, Align::Center, DARK.text);
        }
        let under_at = at(middle.x, top + 18.0 * lines.len() as f32 + 2.0);
        self.canvas.text(&under, under_at, t::SMALL, Align::Center, DARK.soft);
        // What else works in the meantime.
        let more = format!(
            "Left stick: windows    Arrows: volume    {} {}: tabs",
            names.left_trigger(),
            names.right_trigger()
        );
        let wide = self.canvas.width(&more, t::SMALL) + 36.0;
        let y = middle.y + 236.0;
        self.plate(Area::new(middle.x - wide / 2.0, y - 17.0, middle.x + wide / 2.0, y + 17.0), 17.0);
        self.canvas.text(&more, at(middle.x, y + 4.5), t::SMALL, Align::Center, DARK.soft);
        self.end();
    }

    /// One thin, faint line. It tells where the pointer has landed, or may go
    /// next, and is not to be looked at.
    fn frame(&mut self, size: Vec2, zoom: f32, there: f32, seen: f32) {
        let whole = size + at(2.0 * LINE_ROOM, 2.0 * LINE_ROOM);
        self.begin(whole, zoom);
        let out = if self.motion.calm { 0.0 } else { (1.0 - there) * 3.0 };
        let by = at(LINE_ROOM - out, LINE_ROOM - out);
        let ink = DARK.accent.fade(seen * there);
        self.canvas.edge(Area { min: by, max: whole - by }, 7.0, 1.0, ink);
        self.end();
    }

    fn found(&mut self, zoom: f32) -> bool {
        const FAR: f32 = 150.0;
        let since = self.motion.since(id("found", self.nth));
        if since > FOUND {
            self.last = None;
            return false;
        }
        self.motion.keep_going();
        let whole = at(2.0 * FAR + 12.0, 2.0 * FAR + 12.0);
        self.begin(whole, zoom);
        let come = (since / FINDS).clamp(0.0, 1.0);
        let left = (1.0 - come).powi(3);
        let far = if self.motion.calm { 26.0 } else { 26.0 + (FAR - 26.0) * left };
        let fade = (since / 0.1).min(1.0) * ((FOUND - since) / 0.2).clamp(0.0, 1.0);
        self.canvas.ring(whole * 0.5, far + 2.0, 6.0, Ink { a: 110, ..DARK.back }.fade(fade));
        self.canvas.ring(whole * 0.5, far, 3.0, DARK.accent.fade(fade));
        self.end();
        true
    }

    fn laser(&mut self, zoom: f32, there: f32) {
        let red = Ink { r: 255, g: 45, b: 48, a: 255 };
        let whole = at(64.0, 64.0);
        self.begin(whole, zoom);
        self.canvas.glow(whole * 0.5, at(60.0, 60.0), red.fade(0.55 * there));
        self.canvas.dot(whole * 0.5, 7.0, red.fade(there));
        self.canvas.dot(whole * 0.5, 3.0, Ink { r: 255, g: 220, b: 216, a: 255 }.fade(there));
        self.end();
    }

    fn keys(&mut self, view: &View, names: ButtonNames, width: f32, zoom: f32, there: f32) {
        let inner = KEYBOARD - 2.0 * EDGE;
        let high = (keys::HEIGHT + PICKS) * inner / keys::WIDTH + 2.0 * EDGE + HINT;
        let whole = at(KEYBOARD + 2.0 * AROUND, high + 2.0 * AROUND);
        self.begin(whole, zoom * width / KEYBOARD);
        self.coming(whole * 0.5, there, 16.0);
        self.plate(Area { min: at(AROUND, AROUND), max: whole - at(AROUND, AROUND) }, 24.0);
        keyboard::draw(&mut self.canvas, &DARK, view, names, at(AROUND + EDGE, AROUND + EDGE), inner);
        let hints = [
            (names.right_trigger(), "press or swipe"),
            (names.of(Button::Left), "erase"),
            (names.of(Button::Top), "space"),
            (names.of(Button::Options), "enter"),
            (names.of(Button::Right), "close"),
        ];
        let line = hints.map(|(button, does)| format!("{button}: {does}")).join("      ");
        let place = at(whole.x / 2.0, whole.y - AROUND - EDGE - 6.0);
        self.canvas.text(&line, place, t::SMALL, Align::Center, DARK.soft);
        self.end();
    }

    /// Large enough to read from a couch.
    fn menu(&mut self, view: &MenuView, names: ButtonNames, zoom: f32, there: f32) {
        const WIDE: f32 = 920.0;
        const TOP: f32 = 86.0;
        const PITCH: f32 = 58.0;
        let big = t::Type { size: 19.0, ..t::NAME };
        let high = TOP + MENU_ROWS as f32 * PITCH + 56.0;
        let whole = at(WIDE + 2.0 * AROUND, high + 2.0 * AROUND);
        self.begin(whole, zoom);
        self.coming(whole * 0.5, there, 14.0);
        let inner = Area { min: at(AROUND, AROUND), max: whole - at(AROUND, AROUND) };
        self.plate(inner, 26.0);
        let [before, here, after] = view.groups;
        let y = inner.min.y + 52.0;
        self.canvas.text(here, at(inner.middle().x, y), t::TITLE, Align::Center, DARK.text);
        for (button, name, x, align) in [
            (Button::L1, before, inner.min.x + 24.0, Align::Left),
            (Button::R1, after, inner.max.x - 24.0, Align::Right),
        ] {
            let key = names.of(button);
            let wide = self.canvas.width(key, t::LABEL) + 18.0;
            let (left, words) = match align {
                Align::Left => (x, x + wide + 10.0),
                Align::Right | Align::Center => (x - wide, x - wide - 10.0),
            };
            let box_ = Area::new(left, y - 21.0, left + wide, y + 3.0);
            self.canvas.fill(box_, 8.0, DARK.raised);
            self.canvas.text(key, box_.middle() + at(0.0, 4.5), t::LABEL, Align::Center, DARK.text);
            self.canvas.text(name, at(words, y - 3.0), t::BODY, align, DARK.faint);
        }
        let column = (WIDE - 36.0) / 2.0;
        for (i, item) in view.items.iter().enumerate() {
            let min = inner.min + at(18.0 + (i % 2) as f32 * column, TOP + (i / 2) as f32 * PITCH);
            let row = Area { min: min + at(4.0, 2.0), max: min + at(column - 4.0, PITCH - 4.0) };
            let on = i == view.chosen;
            let ink = if on { DARK.on_accent } else { DARK.text };
            self.canvas.fill(row, 14.0, if on { DARK.accent } else { DARK.card });
            let y = row.middle().y;
            self.canvas.icon(item.icon(), at(row.min.x + 30.0, y), 24.0, if on { ink } else { DARK.soft });
            self.canvas.short(
                item.name(),
                at(row.min.x + 58.0, y + 6.5),
                big,
                column - 84.0,
                Align::Left,
                ink,
            );
        }
        if view.items.is_empty() {
            let place = at(inner.middle().x, inner.min.y + TOP + 90.0);
            self.canvas.text("Nothing here yet", place, big, Align::Center, DARK.soft);
        }
        let y = inner.max.y - 22.0;
        let hints = format!(
            "Left stick or arrows: move      {}: choose      {}: close",
            names.of(Button::Bottom),
            names.of(Button::Right)
        );
        self.canvas.text(&hints, at(inner.min.x + 26.0, y), t::BODY, Align::Left, DARK.soft);
        let (at_, of) = view.place;
        if of > 0 {
            let count = format!("{at_} of {of}");
            self.canvas.text(&count, at(inner.max.x - 26.0, y), t::BODY, Align::Right, DARK.soft);
        }
        self.end();
    }

    /// Draws the icon: a controller, in the colour of the mood.
    pub fn icon(&mut self, side: u32, mood: Mood) {
        self.canvas.begin(side as f32 / 32.0, side, side);
        let ink = mood.ink();
        let c = &mut self.canvas;
        c.fill(Area::new(1.0, 8.0, 31.0, 21.0), 6.5, ink);
        c.fill(Area::new(1.0, 11.0, 10.0, 26.0), 4.5, ink);
        c.fill(Area::new(22.0, 11.0, 31.0, 26.0), 4.5, ink);
        for x in [11.5, 20.5] {
            c.dot(at(x, 14.5), 2.5, DARK.on_accent);
        }
        self.end();
    }
}

/// Space around the thin line, for its way in.
pub const LINE_ROOM: f32 = 5.0;
/// How solid it is.
const LINE_SEEN: f32 = 0.42;
/// How solid the one around the next thing is. It may stay for long.
const NEXT_SEEN: f32 = 0.36;

#[cfg(test)]
mod tests {
    use super::*;
    use brain::{Method, Typist, WHEEL};
    use model::PadFamily;

    const NAMES: ButtonNames = ButtonNames(PadFamily::DualShock4);

    fn menu() -> Float {
        let window = |title: &str| MenuItem::Window(title.to_owned(), 0);
        let items = vec![
            window("Holiday photos - File Explorer"),
            window("A very long title of a page in a browser that does not fit - Browser"),
            MenuItem::Program("Calculator".to_owned()),
            MenuItem::Action(Does::Paste),
            MenuItem::Action(Does::SlowPointer),
            MenuItem::Action(Does::MagnifyIn),
            MenuItem::Action(Does::PlayPause),
            MenuItem::Action(Does::CloseWindow),
            MenuItem::Program("Paint".to_owned()),
            MenuItem::Action(Does::Desktop),
            MenuItem::Action(Does::PreviousDesktop),
            MenuItem::Action(Does::Settings),
            MenuItem::Action(Does::Keyboard),
            MenuItem::Action(Does::DragLock),
        ];
        let groups = ["Yours", "Used most", "Open windows"];
        Float::Menu(Box::new(MenuView { groups, items, chosen: 2, place: (3, 14) }), NAMES)
    }

    fn everything() -> Vec<(&'static str, Float)> {
        let view = Typist::new(Method::GyroSwipe, 2).view();
        let hints = vec![("Triangle", "stop"), ("Square", "erase"), ("R1", "enter"), ("Circle", "close")];
        vec![
            ("sign", Float::Sign("The controller is on.".into(), Mood::Moving)),
            ("menu", menu()),
            ("bar", Float::Bar("Listening. Say what you want to type.".into(), Mood::Typing, hints)),
            ("wheel", Float::Wheel(WHEEL, NAMES, Some(1))),
            ("frame", Float::Frame(180.0, 60.0)),
            ("next", Float::Next(180.0, 60.0)),
            ("found", Float::Found),
            ("laser", Float::Laser),
            ("keyboard", Float::Keyboard(Box::new(view), NAMES, 900.0)),
        ]
    }

    /// Draws for half a second.
    fn show(floating: &mut Floating, from_s: f64, what: Option<&Float>) -> usize {
        (0..30).filter(|i| floating.draw(from_s + f64::from(*i) / 60.0, false, 1.5, what)).count()
    }

    #[test]
    fn each_comes_in_stays_and_goes_faster_than_it_came() {
        for (name, what) in everything() {
            let mut floating = Floating::new().unwrap();
            assert!(!floating.draw(0.5, false, 1.0, None), "nothing yet");
            assert_eq!(show(&mut floating, 1.0, Some(&what)), 30, "{name}");
            let all = floating.canvas().pixels();
            assert!(all.iter().any(|p| p >> 24 > 90), "{name} can be seen");
            assert_eq!(all[0], 0, "{name}: the corner lets everything through");
            // Windows shows wrong colours if one is stronger than its share.
            assert!(
                all.iter().all(|p| p.to_be_bytes()[1..].iter().all(|c| *c <= p.to_be_bytes()[0])),
                "{name}"
            );
            if name == "next" {
                assert_eq!(show(&mut floating, 2.0, None), 0, "gone at once");
            } else if name != "found" {
                let frames = show(&mut floating, 2.0, None);
                assert!((1..18).contains(&frames), "{name} took {frames} pictures to go");
            }
        }
    }

    #[test]
    fn the_ring_goes_by_itself() {
        let mut floating = Floating::new().unwrap();
        let shown =
            (0..120).filter(|i| floating.draw(f64::from(*i) / 60.0, false, 1.0, Some(&Float::Found))).count();
        assert!((40..70).contains(&shown), "{shown}");
        floating.again();
        assert!(floating.draw(3.0, false, 1.0, Some(&Float::Found)), "and comes again");
    }

    #[test]
    fn the_line_is_thin_and_faint() {
        let mut floating = Floating::new().unwrap();
        for i in 0..40 {
            floating.draw(f64::from(i) / 60.0, false, 1.0, Some(&Float::Frame(120.0, 48.0)));
        }
        assert!(!floating.is_moving());
        let (width, height) = floating.canvas().size();
        let row = (height / 2 * width) as usize..(height / 2 * width + width) as usize;
        let row = &floating.canvas().pixels()[row];
        let seen: Vec<u32> = row.iter().map(|p| p >> 24).filter(|a| *a > 0).collect();
        assert_eq!(seen.len(), 2, "one pixel on each side: {seen:?}");
        assert!(seen.iter().all(|a| *a < 115), "less than half solid: {seen:?}");
    }

    #[test]
    fn a_long_sign_gets_a_second_line_instead_of_running_off() {
        let mut floating = Floating::new().unwrap();
        let mut size = |text: &str| {
            show(&mut floating, 1.0, Some(&Float::Sign(text.into(), Mood::Warning)));
            floating.canvas().size()
        };
        let (narrow, low) = size("Short");
        let (wide, high) =
            size("This window runs as administrator, and Windows blocks the controller there.");
        assert!(wide > narrow && wide < 1000 && high > low, "{wide} by {high}");
    }

    #[test]
    fn with_less_movement_nothing_dances() {
        let mut floating = Floating::new().unwrap();
        let (_, bar) = everything().remove(1);
        for i in 0..40 {
            floating.draw(f64::from(i) / 60.0, true, 1.0, Some(&bar));
        }
        assert!(!floating.is_moving());
    }

    /// Pictures to look at: `cargo test -p screen floats -- --ignored`.
    #[test]
    #[ignore = "writes pictures"]
    fn floats() {
        for (name, what) in everything() {
            let mut floating = Floating::new().unwrap();
            show(&mut floating, 1.0, Some(&what));
            let file = std::env::temp_dir().join(format!("f-{name}.png"));
            std::fs::write(file, floating.canvas().png().unwrap()).unwrap();
        }
    }
}
