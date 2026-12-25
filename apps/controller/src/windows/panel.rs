//! The app's own window: the picture from `screen`, in a window of Windows.

use crate::session::Place;
use desktop::{PanelKey, PanelWindow, TextBox, Used};
use model::{Area, TargetKind};
use screen::{Facts, Input, WINDOW, Want, Window};
use std::error::Error;
use std::sync::Arc;
use std::time::Instant;
use targets::OwnWindow;

/// A line of real letters, in units.
const LINE: f32 = 24.0;

pub struct OwnPanel {
    window: PanelWindow,
    inside: Window,
    own: Arc<OwnWindow>,
    /// What the last picture showed.
    shown: Option<Facts>,
    /// The person did something that no picture shows yet.
    used: bool,
    heard: bool,
    began: Instant,
    places: Vec<(Area, TargetKind)>,
}

impl OwnPanel {
    pub fn new(title: &str, icon: &[u32], own: Arc<OwnWindow>) -> Result<Self, Box<dyn Error>> {
        Ok(Self {
            window: PanelWindow::new(title, icon)?,
            inside: Window::new()?,
            own,
            shown: None,
            used: false,
            heard: false,
            began: Instant::now(),
            places: Vec::new(),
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

    /// Something in it is on its way, so the next picture is due soon.
    pub fn is_moving(&self) -> bool {
        (self.inside.is_moving() || self.used) && self.window.is_open()
    }

    /// Something was typed or said into the box of the guide.
    pub const fn heard(&self) -> bool {
        self.heard
    }

    /// Opens it on this screen, smaller if the screen is.
    pub fn open(&mut self, place: Place) {
        let room = place.free.size();
        let zoom = place.zoom.min(room.x * 0.96 / WINDOW.0).min(room.y * 0.92 / WINDOW.1);
        let size = |units: f32| (units * zoom).round().max(1.0) as u32;
        self.window.open(place.free, size(WINDOW.0), size(WINDOW.1), place.zoom);
        self.used = true;
    }

    /// Draws it again if anything in it has changed. Returns what the person
    /// wants.
    pub fn refresh(&mut self, facts: &Facts) -> Vec<Want> {
        if !self.window.is_open() {
            self.own.is_gone();
            self.used = false;
            return Vec::new();
        }
        if !self.is_moving() && self.shown.as_ref() == Some(facts) {
            return Vec::new();
        }
        let look = |facts: &Facts| (Window::is_dark(facts), Window::colours(facts));
        let (dark, [title, text, back]) = look(facts);
        if self.shown.as_ref().map(look) != Some(look(facts)) {
            self.window.colour(dark, title);
        }
        self.used = false;
        let (width, height) = self.window.size();
        let wants = self.inside.frame(self.began.elapsed().as_secs_f64(), width, height, facts);
        let canvas = self.inside.canvas();
        let drawn = self.window.show(|to, new| {
            if new {
                to.copy_from_slice(canvas.pixels());
                return Vec::new();
            }
            canvas.copy_changes(to)
        });
        if drawn.is_err() {
            // Out of memory for pictures. The controller works without them.
        }
        let wanted = self.inside.text_box().map(|area| TextBox {
            area,
            text,
            back,
            line: LINE * width as f32 / WINDOW.0,
        });
        self.heard &= wanted.is_some();
        self.window.text_box(wanted);
        self.shown = Some(facts.clone());
        let mut places = self.inside.places();
        places.extend(self.inside.text_box().map(|area| (area, TargetKind::Text)));
        if places != self.places {
            self.places = places;
            self.tell_places();
        }
        wants
    }

    /// Lets the pointer lock on to what is in this window.
    fn tell_places(&self) {
        let corner = self.window.corner();
        let there = |a: Area| Area { min: a.min + corner, max: a.max + corner };
        self.own
            .shows(self.window.id(), self.places.iter().map(|(area, kind)| (there(*area), *kind)).collect());
    }

    /// Takes in what the person does with the window. True when it was just
    /// closed.
    pub fn take(&mut self, how: Used) -> bool {
        let input = match how {
            Used::Over(x, y) => Input::Over(x as f32, y as f32),
            Used::Away => Input::Away,
            Used::Down(x, y) => Input::Down(x as f32, y as f32),
            Used::Up(x, y) => Input::Up(x as f32, y as f32),
            Used::Wheel(parts) => Input::Wheel(parts as f32 / 120.0),
            Used::Key(PanelKey::Next) => Input::Next,
            Used::Key(PanelKey::Before) => Input::Before,
            Used::Key(PanelKey::Less) => Input::Less,
            Used::Key(PanelKey::More) => Input::More,
            Used::Key(PanelKey::Press) => Input::Press,
            Used::Key(PanelKey::Escape) => Input::Escape,
            Used::Typed => {
                self.heard = true;
                return false;
            }
            Used::Closed => {
                self.inside.closed();
                self.window.text_box(None);
                (self.shown, self.heard) = (None, false);
                self.places.clear();
                self.own.is_gone();
                return true;
            }
            Used::Placed => {
                if self.window.is_open() {
                    self.used = true;
                    self.tell_places();
                }
                return false;
            }
        };
        self.inside.take(input);
        self.used = true;
        false
    }
}
