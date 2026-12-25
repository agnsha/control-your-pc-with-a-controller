//! Pictures that float over other windows: the keyboard, the sign that says
//! what is going on, the list of quick actions, and the icon.

use crate::ButtonNames;
use crate::canvas::{Align, Canvas, Weight};
use crate::keyboard::{PICKS_SHARE, draw_keyboard};
use crate::theme::{self as t, Ink};
use brain::View;
use model::{Button, Vec2};

/// Page units; the keyboard is laid out this wide and then scaled.
const KEYBOARD: f32 = 900.0;
const EDGE: f32 = 18.0;
const HINT: f32 = 34.0;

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
            Self::Moving => t::ACCENT,
            Self::Typing => t::GOOD,
            Self::Quick | Self::Warning => t::AMBER,
            Self::Off => t::WRONG,
        }
    }
}

/// Draws one floating picture at a time.
#[derive(Debug)]
pub struct Floating {
    canvas: Canvas,
}

impl Floating {
    /// Prepares the fonts.
    ///
    /// # Errors
    /// If a font inside the app is damaged.
    pub fn new() -> Result<Self, &'static str> {
        Ok(Self { canvas: Canvas::new()? })
    }

    /// The picture that was drawn last.
    #[must_use]
    pub const fn canvas(&self) -> &Canvas {
        &self.canvas
    }

    fn begin(&mut self, page: (f32, f32), scale: f32) -> bool {
        let pixels = |units: f32| (units * scale).round().max(1.0) as u32;
        let clear = t::BACKGROUND.fade(0);
        self.canvas.begin(pixels(page.0), pixels(page.1), page, clear)
    }

    fn panel(&mut self, page: (f32, f32), radius: f32) {
        self.canvas.rounded(Vec2::ZERO, Vec2::new(page.0, page.1), radius, t::BACKGROUND.fade(238));
    }

    /// Draws the keyboard, `width` pixels wide.
    pub fn keyboard(&mut self, view: &View, names: ButtonNames, width: f32) {
        let inner = KEYBOARD - 2.0 * EDGE;
        let key = inner / keys::WIDTH;
        let page = (KEYBOARD, (keys::HEIGHT + PICKS_SHARE) * key + 2.0 * EDGE + HINT);
        if !self.begin(page, width / KEYBOARD) {
            return;
        }
        self.panel(page, 20.0);
        let height = draw_keyboard(&mut self.canvas, view, names, true, Vec2::new(EDGE, EDGE), inner);
        let hints = [
            (names.right_trigger(), "press or swipe"),
            (names.of(Button::Left), "erase"),
            (names.of(Button::Top), "space"),
            (names.of(Button::Options), "enter"),
            (names.of(Button::Right), "close"),
        ];
        let at = Vec2::new(EDGE + inner / 2.0, EDGE + height + HINT * 0.85);
        let line = hints.map(|(button, does)| format!("{button}: {does}")).join("      ");
        self.canvas.text(&line, at, t::SIZE_SMALL, Weight::Regular, Align::Center, t::TEXT_SOFT);
    }

    /// Draws a sign with one line, or two if it is long.
    pub fn sign(&mut self, text: &str, mood: Mood, zoom: f32) {
        // Letters have to be measured at the size they are drawn in.
        if !self.begin((1.0, 1.0), zoom) {
            return;
        }
        let lines = self.canvas.wrap(text, 520.0, t::SIZE_BODY, Weight::Regular);
        let widest = lines
            .iter()
            .map(|line| self.canvas.text_width(line, t::SIZE_BODY, Weight::Regular))
            .fold(0.0, f32::max);
        let line_height = t::SIZE_BODY * 1.4;
        let page = (widest + 66.0, line_height * lines.len() as f32 + 22.0);
        if !self.begin(page, zoom) {
            return;
        }
        self.panel(page, 23.0);
        self.canvas.rounded(Vec2::new(19.0, page.1 / 2.0 - 6.0), Vec2::new(12.0, 12.0), 6.0, mood.ink());
        for (i, line) in lines.iter().enumerate() {
            let at = Vec2::new(44.0, 11.0 + line_height * (i as f32 + 0.72));
            self.canvas.text(line, at, t::SIZE_BODY, Weight::Regular, Align::Left, t::TEXT);
        }
    }

    /// Draws the list of quick actions.
    pub fn quick(&mut self, names: ButtonNames, zoom: f32) {
        let rows: [(String, &str); 10] = [
            ("Left stick".into(), "Switch windows"),
            ("Right stick".into(), "Volume"),
            (names.of(Button::Bottom).into(), "Play or pause"),
            (names.of(Button::Left).into(), "Mute"),
            (names.of(Button::Top).into(), "All windows"),
            (names.of(Button::Right).into(), "Close tab"),
            ("D-pad".into(), "Snap the window"),
            (names.right_trigger().into(), "Next tab"),
            (names.left_trigger().into(), "Previous tab"),
            (names.of(Button::R1).into(), "Enter"),
        ];
        let row_height = 31.0;
        let page = (310.0, row_height * rows.len() as f32 + 32.0);
        if !self.begin(page, zoom) {
            return;
        }
        self.panel(page, 20.0);
        for (i, (button, does)) in rows.iter().enumerate() {
            let y = 16.0 + row_height * (i as f32 + 0.68);
            self.canvas.text(button, Vec2::new(22.0, y), t::SIZE_BODY, Weight::Bold, Align::Left, t::AMBER);
            self.canvas.text(does, Vec2::new(138.0, y), t::SIZE_BODY, Weight::Regular, Align::Left, t::TEXT);
        }
    }

    /// Draws the icon: a controller, in the colour of the mood.
    pub fn icon(&mut self, side: u32, mood: Mood) {
        if !self.canvas.begin(side, side, (32.0, 32.0), t::BACKGROUND.fade(0)) {
            return;
        }
        let ink = mood.ink();
        let c = &mut self.canvas;
        c.rounded(Vec2::new(1.0, 8.0), Vec2::new(30.0, 13.0), 6.5, ink);
        c.rounded(Vec2::new(1.0, 11.0), Vec2::new(9.0, 15.0), 4.5, ink);
        c.rounded(Vec2::new(22.0, 11.0), Vec2::new(9.0, 15.0), 4.5, ink);
        for x in [9.0, 19.0] {
            c.rounded(Vec2::new(x, 12.0), Vec2::new(5.0, 5.0), 2.5, t::ON_ACCENT);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use brain::{Method, Typist};
    use model::PadFamily;

    const NAMES: ButtonNames = ButtonNames(PadFamily::DualShock4);

    fn pixels(floating: &Floating) -> Vec<u32> {
        let (width, height) = floating.canvas().size();
        let mut all = vec![0; (width * height) as usize];
        floating.canvas().copy_see_through(&mut all);
        all
    }

    #[test]
    fn floating_pictures_have_see_through_corners_and_a_solid_middle() {
        let mut floating = Floating::new().unwrap();
        let view = Typist::new(Method::GyroSwipe, 2).view();
        let mut check = |draw: &dyn Fn(&mut Floating)| {
            draw(&mut floating);
            let all = pixels(&floating);
            assert_eq!(all[0], 0, "the corner lets everything through");
            assert!(all[all.len() / 2] >> 24 > 200, "the middle does not");
            // Windows shows wrong colours if one is stronger than its share.
            assert!(all.iter().all(|p| p.to_be_bytes()[1..].iter().all(|c| *c <= p.to_be_bytes()[0])));
        };
        check(&|f| f.keyboard(&view, NAMES, 900.0));
        check(&|f| f.sign("Typing", Mood::Typing, 1.0));
        check(&|f| f.quick(NAMES, 1.5));
    }

    #[test]
    fn a_long_sign_gets_a_second_line_instead_of_running_off() {
        let mut floating = Floating::new().unwrap();
        floating.sign("Short", Mood::Off, 1.0);
        let (narrow, low) = floating.canvas().size();
        floating.sign(
            "This window runs as administrator, and Windows blocks the controller there.",
            Mood::Warning,
            1.0,
        );
        let (wide, high) = floating.canvas().size();
        assert!(wide > narrow && wide < 640 && high > low, "{wide} by {high}");
    }
}
