//! Things that can be pressed, dragged and switched, and what they all share.
//!
//! A page draws its things from top to bottom, every time anew. Each of them
//! has a number, says where it is, and learns at once whether it was clicked.
//! So what is seen and what can be used are always the same.

use crate::canvas::{Align, Canvas, Moved};
use crate::motion::{Motion, id};
use crate::theme::{self as t, Ink, Theme};
use model::{Area, TargetKind, Vec2};
use std::collections::VecDeque;

/// What the mouse and the keyboard do in the window, in its pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Input {
    /// The mouse is here now.
    Over(f32, f32),
    /// It left the window.
    Away,
    /// Its button went down.
    Down(f32, f32),
    /// Its button went up.
    Up(f32, f32),
    /// The wheel turned by this many notches. Up is more than 0.
    Wheel(f32),
    /// The Tab key, and with Shift.
    Next,
    /// See [`Self::Next`].
    Before,
    /// Enter or the space bar.
    Press,
    /// The arrow keys.
    Less,
    /// See [`Self::Less`].
    More,
    /// The Escape key.
    Escape,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Hit {
    id: u64,
    /// In pixels.
    area: Area,
    kind: TargetKind,
}

/// How something that can be pressed is doing.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Touch {
    /// How much the pointer is on it, 0 to 1.
    pub(crate) over: f32,
    /// How much it is pressed.
    pub(crate) down: f32,
    pub(crate) clicked: bool,
}

/// What a button looks like.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    /// The one that most people want.
    Main,
    Plain,
    /// Only words until the pointer is on it.
    Quiet,
    Danger,
}

#[derive(Debug)]
pub(crate) struct Ui {
    pub(crate) c: Canvas,
    pub(crate) m: Motion,
    pub(crate) t: Theme,
    hits: Vec<Hit>,
    /// What was there in the picture before, which is what was clicked on.
    seen: Vec<Hit>,
    at: Option<Vec2>,
    held: Option<u64>,
    clicks: VecDeque<u64>,
    clicked: Option<u64>,
    /// A slider was let go.
    let_go: Option<u64>,
    focus: Option<u64>,
    /// The next key moves this slider.
    pushed: Option<(u64, f32)>,
    pub(crate) escape: bool,
    /// Notches of the wheel since the picture before.
    pub(crate) wheel: f32,
    /// A click on nothing at all.
    pub(crate) missed: Option<Vec2>,
}

impl Ui {
    pub(crate) fn new() -> Result<Self, &'static str> {
        Ok(Self {
            c: Canvas::new()?,
            m: Motion::default(),
            t: t::LIGHT,
            hits: Vec::new(),
            seen: Vec::new(),
            at: None,
            held: None,
            clicks: VecDeque::new(),
            clicked: None,
            let_go: None,
            focus: None,
            pushed: None,
            escape: false,
            wheel: 0.0,
            missed: None,
        })
    }

    fn under(&self, at: Vec2) -> Option<u64> {
        // What was drawn last is in front.
        self.seen.iter().rev().find(|hit| hit.area.contains(at)).map(|hit| hit.id)
    }

    pub(crate) fn take(&mut self, input: Input) {
        match input {
            Input::Over(x, y) => self.at = Some(Vec2::new(x, y)),
            Input::Away => self.at = None,
            Input::Down(x, y) => {
                self.at = Some(Vec2::new(x, y));
                self.focus = None;
                self.held = self.under(Vec2::new(x, y));
                self.missed = self.held.is_none().then_some(Vec2::new(x, y));
            }
            Input::Up(x, y) => {
                self.at = Some(Vec2::new(x, y));
                let Some(held) = self.held.take() else { return };
                self.let_go = Some(held);
                // Like everywhere else, moving off before letting go is a no.
                if self.under(Vec2::new(x, y)) == Some(held) {
                    self.clicks.push_back(held);
                }
            }
            Input::Wheel(by) => self.wheel += by,
            Input::Next | Input::Before => {
                let place = self.focus.and_then(|f| self.seen.iter().position(|hit| hit.id == f));
                let count = self.seen.len().max(1);
                let by = if input == Input::Next { 1 } else { count - 1 };
                let next = place.map_or(0, |i| (i + by) % count);
                self.focus = self.seen.get(next).map(|hit| hit.id);
            }
            Input::Press => self.clicks.extend(self.focus),
            Input::Less => self.pushed = self.focus.map(|f| (f, -0.05)),
            Input::More => self.pushed = self.focus.map(|f| (f, 0.05)),
            Input::Escape => self.escape = true,
        }
    }

    pub(crate) fn begin(&mut self, now_s: f64, theme: Theme, calm: bool, scale: f32, size: (u32, u32)) {
        self.t = theme;
        self.m.calm = calm;
        self.m.begin(now_s);
        self.c.begin(scale, size.0, size.1);
        self.hits.clear();
        self.clicked = self.clicks.pop_front();
    }

    pub(crate) fn finish(&mut self) {
        if let Some(focus) = self.focus
            && let Some(hit) = self.hits.iter().find(|hit| hit.id == focus)
        {
            let grow = Vec2::new(3.0, 3.0);
            self.c.edge_in_pixels(Area { min: hit.area.min - grow, max: hit.area.max + grow }, 12.0, 2.0, self.t.accent);
        }
        self.c.finish(self.t.back);
        std::mem::swap(&mut self.seen, &mut self.hits);
        if !self.clicks.is_empty() {
            self.m.keep_going();
        }
        (self.escape, self.wheel, self.pushed, self.let_go, self.missed) = (false, 0.0, None, None, None);
    }

    /// Things that the controller can jump to, in pixels of the window.
    pub(crate) fn places(&self) -> Vec<(Area, TargetKind)> {
        self.seen.iter().map(|hit| (hit.area, hit.kind)).collect()
    }

    /// What was drawn so far can't be used, because something is in front.
    pub(crate) fn cover(&mut self) {
        self.hits.clear();
    }

    /// Where the mouse is, in units of what is being drawn.
    pub(crate) fn mouse(&self) -> Option<Vec2> {
        self.at.map(|at| self.c.to_units(at))
    }

    /// Something that can be pressed.
    pub(crate) fn touch(&mut self, id: u64, area: Area) -> Touch {
        let on_screen = self.c.seen(area);
        if let Some(area) = on_screen {
            self.hits.push(Hit { id, area, kind: TargetKind::Click });
        }
        let over = self.at.is_some_and(|at| on_screen.is_some_and(|a| a.contains(at)) && self.under(at) == Some(id));
        let down = self.held == Some(id) && over;
        Touch {
            over: self.m.fade(id ^ 1, over && self.held.is_none_or(|held| held == id)),
            down: self.m.fade(id ^ 2, down),
            clicked: self.clicked == Some(id),
        }
    }

    /// Draws something that gives way a little when it is pressed.
    pub(crate) fn giving<T>(&mut self, touch: Touch, area: Area, draw: impl FnOnce(&mut Self) -> T) -> T {
        let give = if self.m.calm { 0.0 } else { touch.down * 0.03 };
        self.moved(Moved { zoom: 1.0 - give, about: area.middle(), ..Moved::default() }, draw)
    }

    pub(crate) fn moved<T>(&mut self, how: Moved, draw: impl FnOnce(&mut Self) -> T) -> T {
        let before = self.c.placed();
        self.c.go(how);
        let done = draw(self);
        self.c.back_to(before);
        done
    }

    pub(crate) fn clipped<T>(&mut self, area: Area, draw: impl FnOnce(&mut Self) -> T) -> T {
        let before = self.c.placed();
        self.c.cut(area);
        let done = draw(self);
        self.c.back_to(before);
        done
    }

    /// The parts of a page come in one after the other, a few hundredths of a
    /// second apart.
    pub(crate) fn enters<T>(&mut self, page: &str, nth: usize, draw: impl FnOnce(&mut Self) -> T) -> T {
        let there = self.m.appear(id(page, nth + 900), true, nth as f32 * 0.035);
        let by = if self.m.calm { 0.0 } else { (1.0 - there) * 10.0 };
        self.moved(Moved { by: Vec2::new(0.0, by), fade: there, ..Moved::default() }, draw)
    }

    /// A surface that things stand on.
    pub(crate) fn card(&mut self, area: Area) {
        let theme = self.t;
        if theme.dark {
            self.c.fill(area, CARD, theme.card);
            self.c.edge(area, CARD, 1.0, theme.shine.fade(0.55));
        } else {
            self.c.shadow(area, CARD, 14.0, 3.0, theme.shadow.fade(0.35));
            self.c.fill(area, CARD, theme.card);
            self.c.edge(area, CARD, 1.0, theme.line.fade(0.7));
        }
    }

    pub(crate) fn button(&mut self, id: u64, area: Area, icon: Option<&str>, says: &str, kind: Kind) -> bool {
        let touch = self.touch(id, area);
        let theme = self.t;
        self.giving(touch, area, |ui| {
            let radius = area.size().y / 2.0;
            let (fill, ink) = match kind {
                Kind::Main => (theme.accent.mix(theme.text, touch.over * 0.12), theme.on_accent),
                Kind::Plain => (theme.raised.mix(theme.raised_over, touch.over), theme.text),
                Kind::Quiet => (theme.raised.fade(touch.over), theme.soft.mix(theme.text, touch.over)),
                Kind::Danger => (theme.raised.mix(theme.wrong, touch.over * 0.16), theme.wrong),
            };
            ui.c.fill(area, radius, fill);
            let face = if kind == Kind::Main { t::STRONG } else { t::NAME };
            let face = t::Type { size: 14.0, ..face };
            let wide = ui.c.width(says, face);
            let mut x = area.middle().x;
            if let Some(icon) = icon {
                let whole = wide + if says.is_empty() { 0.0 } else { 23.0 };
                ui.c.icon(icon, Vec2::new(x - whole / 2.0 + if says.is_empty() { 0.0 } else { 8.0 }, area.middle().y), 16.0, ink);
                x += 11.5;
            }
            ui.c.text(says, Vec2::new(x, area.middle().y + 5.0), face, Align::Center, ink);
        });
        touch.clicked
    }

    /// How wide a button has to be for its words.
    pub(crate) fn button_wide(&self, icon: bool, says: &str) -> f32 {
        self.c.width(says, t::Type { size: 14.0, ..t::STRONG }) + 34.0 + if icon { 23.0 } else { 0.0 }
    }

    /// A switch, 44 wide and 26 high. The whole of `row` works it.
    pub(crate) fn switch(&mut self, id: u64, row: Area, min: Vec2, on: bool) -> bool {
        let touch = self.touch(id, row);
        self.switch_only(id, touch, min, on);
        touch.clicked
    }

    pub(crate) fn switch_only(&mut self, id: u64, touch: Touch, min: Vec2, on: bool) {
        let theme = self.t;
        let area = Area { min, max: min + Vec2::new(44.0, 26.0) };
        let slid = self.m.glide(id ^ 4, f32::from(u8::from(on)));
        let colour = self.m.fade(id ^ 8, on);
        let off = theme.groove.mix(theme.soft, touch.over * 0.18);
        self.c.fill(area, 13.0, off.mix(theme.accent, colour));
        // The knob gets a little wider under the finger.
        let wide = 22.0 + if self.m.calm { 0.0 } else { touch.down * 4.0 };
        let left = min.x + 2.0 + (40.0 - wide) * slid;
        let knob = Area::new(left, min.y + 2.0, left + wide, min.y + 24.0);
        self.c.shadow(knob, 11.0, 3.0, 1.0, theme.shadow.fade(0.8));
        self.c.glide(knob, 11.0, theme.knob);
    }

    /// A slider. Returns where it was dragged to, and whether it was let go.
    pub(crate) fn slider(&mut self, id: u64, area: Area, share: f32) -> Option<(f32, bool)> {
        let touch = self.touch(id, area);
        let theme = self.t;
        let (left, right, y) = (area.min.x + 10.0, area.max.x - 10.0, area.middle().y);
        let dragged = (self.held == Some(id))
            .then(|| self.mouse())
            .flatten()
            .map(|at| ((at.x - left) / (right - left)).clamp(0.0, 1.0));
        let pushed = self.pushed.filter(|(whose, _)| *whose == id).map(|(_, by)| (share + by).clamp(0.0, 1.0));
        // Under the hand it is where the hand is, and else it glides.
        let share = dragged.or(pushed).unwrap_or(share);
        let shown = if dragged.is_some() {
            self.m.put(id ^ 4, share);
            share
        } else {
            self.m.glide(id ^ 4, share)
        };
        let x = left + (right - left) * shown;
        self.c.fill(Area::new(left - 2.0, y - 2.5, right + 2.0, y + 2.5), 2.5, theme.groove);
        self.c.glide(Area::new(left - 2.0, y.round() - 2.5, x, y.round() + 2.5), 2.5, theme.accent);
        let size = 9.0 + touch.over * 1.0 + touch.down * 1.5;
        let knob = Area::new(x - size, y - size, x + size, y + size);
        self.c.shadow(knob, size, 4.0, 1.5, theme.shadow);
        self.c.dot(Vec2::new(x, y), size, theme.knob);
        if !theme.dark {
            self.c.ring(Vec2::new(x, y), size, 1.0, theme.line);
        }
        let let_go = self.let_go == Some(id);
        dragged.map(|share| (share, false)).or_else(|| (let_go || pushed.is_some()).then_some((share, true)))
    }

    /// A few choices side by side, one of them chosen.
    pub(crate) fn choices(&mut self, id: u64, area: Area, names: &[&str], chosen: usize) -> Option<usize> {
        let theme = self.t;
        let radius = area.size().y / 2.0;
        self.c.fill(area, radius, theme.raised);
        let each = area.size().x / names.len().max(1) as f32;
        let place = self.m.glide(id ^ 4, chosen as f32);
        let left = area.min.x + place * each + 3.0;
        let thumb = Area::new(left, area.min.y + 3.0, left + each - 6.0, area.max.y - 3.0);
        self.c.shadow(thumb, radius, 4.0, 1.0, theme.shadow.fade(0.6));
        self.c.glide(thumb, radius - 3.0, if theme.dark { theme.raised_over.mix(theme.text, 0.12) } else { theme.card });
        let mut picked = None;
        for (i, name) in names.iter().enumerate() {
            let x = area.min.x + each * i as f32;
            let part = Area::new(x, area.min.y, x + each, area.max.y);
            let touch = self.touch(id ^ (16 + i as u64), part);
            let ink = theme.soft.mix(theme.text, if i == chosen { 1.0 } else { touch.over * 0.7 });
            self.c.text(name, part.middle() + Vec2::new(0.0, 4.5), t::LABEL, Align::Center, ink);
            if touch.clicked {
                picked = Some(i);
            }
        }
        picked
    }

    /// The name of a button on the controller, as printed on it.
    pub(crate) fn key(&mut self, says: &str, left: f32, middle: f32, lit: f32) -> f32 {
        let theme = self.t;
        let wide = (self.c.width(says, t::LABEL) + 16.0).max(26.0);
        let area = Area::new(left, middle - 12.0, left + wide, middle + 12.0);
        self.c.fill(area, 7.0, theme.raised.mix(theme.accent, lit));
        self.c.text(says, Vec2::new(left + wide / 2.0, middle + 4.5), t::LABEL, Align::Center, theme.text.mix(theme.on_accent, lit));
        wide
    }

    pub(crate) fn ink_for(&self, on: bool) -> Ink {
        if on { self.t.text } else { self.t.soft }
    }
}

/// How round the corners of a card are.
pub(crate) const CARD: f32 = 16.0;
