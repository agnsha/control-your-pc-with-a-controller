//! Pictures that float over other windows: the keyboard, the sign that says
//! what is going on, the list of quick actions, and the icon.

use crate::ButtonNames;
use crate::canvas::{Align, Canvas, Weight};
use crate::keyboard::{PICKS_SHARE, draw_keyboard};
use crate::theme::{self as t, Ink};
use brain::{View, WHEEL};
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

    /// Draws one line of buttons and what they do, under a few words.
    pub fn bar(&mut self, says: &str, mood: Mood, hints: &[(&str, &str)], zoom: f32) {
        if !self.begin((1.0, 1.0), zoom) {
            return;
        }
        let (gap, between) = (7.0, 22.0);
        let c = &mut self.canvas;
        let parts: Vec<(f32, f32)> = hints
            .iter()
            .map(|(button, does)| {
                (
                    c.text_width(button, t::SIZE_SMALL, Weight::Bold),
                    c.text_width(does, t::SIZE_SMALL, Weight::Regular),
                )
            })
            .collect();
        let hints_wide = parts.iter().map(|(a, b)| a + gap + b + between).sum::<f32>() - between;
        let says_wide = c.text_width(says, t::SIZE_BODY, Weight::Regular) + 26.0;
        let page = (hints_wide.max(says_wide) + 48.0, 78.0);
        if !self.begin(page, zoom) {
            return;
        }
        self.panel(page, 20.0);
        let left = (page.0 - says_wide) / 2.0;
        self.canvas.dot(Vec2::new(left + 6.0, 26.0), 6.0, mood.ink());
        let at = Vec2::new(left + 24.0, 32.0);
        self.canvas.text(says, at, t::SIZE_BODY, Weight::Regular, Align::Left, t::TEXT);
        let mut x = (page.0 - hints_wide) / 2.0;
        for ((button, does), (a, b)) in hints.iter().zip(parts) {
            let at = |x: f32| Vec2::new(x, 59.0);
            self.canvas.text(button, at(x), t::SIZE_SMALL, Weight::Bold, Align::Left, t::AMBER);
            let far = at(x + a + gap);
            self.canvas.text(does, far, t::SIZE_SMALL, Weight::Regular, Align::Left, t::TEXT_SOFT);
            x += a + gap + b + between;
        }
    }

    /// Draws a thin frame, this many pixels wide and high.
    pub fn frame(&mut self, width: f32, height: f32, zoom: f32) {
        let page = (width / zoom, height / zoom);
        if !self.begin(page, zoom) {
            return;
        }
        let size = |by: f32| Vec2::new(page.0 - 2.0 * by, page.1 - 2.0 * by);
        // Dark outside and light inside, so it shows on any background.
        self.canvas.outline(Vec2::new(1.0, 1.0), size(1.0), 6.0, 1.5, t::BACKGROUND.fade(110));
        self.canvas.outline(Vec2::new(2.5, 2.5), size(2.5), 5.0, 2.0, t::ACCENT.fade(210));
    }

    /// Draws the quick wheel, with the slice that is chosen, and what else
    /// works while it is open.
    pub fn quick(&mut self, names: ButtonNames, chosen: Option<usize>, zoom: f32) {
        let page = (520.0, 500.0);
        if !self.begin(page, zoom) {
            return;
        }
        let middle = Vec2::new(page.0 / 2.0, 205.0);
        self.panel(page, 28.0);
        let c = &mut self.canvas;
        c.ring(middle, 60.0, 2.0, t::KEY);
        for (i, does) in WHEEL.into_iter().enumerate() {
            let turn = i as f32 / WHEEL.len() as f32 * std::f32::consts::TAU;
            // Wider than high, because words are.
            let at = middle + Vec2::new(turn.sin() * 172.0, -turn.cos() * 156.0);
            // The slanted ones stay clear of the top and bottom ones.
            let at = if i % 2 == 1 {
                Vec2::new(at.x + 14.0 * turn.sin(), middle.y + (at.y - middle.y) * 0.86)
            } else {
                at
            };
            let size = Vec2::new(148.0, 40.0);
            let on = chosen == Some(i);
            c.rounded(at - size * 0.5, size, 12.0, if on { t::AMBER } else { t::KEY });
            let ink = if on { t::ON_ACCENT } else { t::TEXT };
            c.text(does.name(), at + Vec2::new(0.0, 5.5), t::SIZE_SMALL, Weight::Regular, Align::Center, ink);
        }
        if let Some(i) = chosen {
            let turn = i as f32 / WHEEL.len() as f32 * std::f32::consts::TAU;
            c.dot(middle + Vec2::new(turn.sin(), -turn.cos()) * 42.0, 13.0, t::AMBER);
        } else {
            c.dot(middle, 13.0, t::TEXT_FAINT);
        }
        let says = match chosen {
            Some(_) => format!("Let go of {} to do it", names.of(Button::L1)),
            None => "Point with the right stick".into(),
        };
        let at = |y: f32| Vec2::new(middle.x, y);
        c.text(&says, at(404.0), t::SIZE_BODY, Weight::Regular, Align::Center, t::TEXT);
        let more = [
            "Left stick: switch windows     Up and down arrows: volume".to_owned(),
            format!(
                "{} and {}: next and previous tab     Side arrows: snap the window",
                names.right_trigger(),
                names.left_trigger()
            ),
        ];
        for (i, line) in more.iter().enumerate() {
            let at = at(434.0 + i as f32 * 24.0);
            c.text(line, at, t::SIZE_SMALL, Weight::Regular, Align::Center, t::TEXT_SOFT);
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
        check(&|f| f.quick(NAMES, Some(2), 1.5));
        check(&|f| f.bar("Listening", Mood::Typing, &[("Triangle", "stop"), ("Square", "erase")], 1.0));
    }

    /// Pictures to look at: `cargo test -p screen floats -- --ignored`.
    #[test]
    #[ignore = "writes pictures"]
    fn floats() {
        let mut floating = Floating::new().unwrap();
        let mut save = |name: &str, draw: &dyn Fn(&mut Floating)| {
            draw(&mut floating);
            std::fs::write(format!("/tmp/float-{name}.png"), floating.canvas().png().unwrap()).unwrap();
        };
        save("wheel", &|f| f.quick(NAMES, Some(1), 1.5));
        let hints = [("Triangle", "stop"), ("Square", "erase"), ("R1", "enter"), ("Circle", "close")];
        save("bar", &|f| f.bar("Listening. Say what you want to type.", Mood::Typing, &hints, 1.5));
        save("frame", &|f| f.frame(180.0, 60.0, 1.5));
    }

    #[test]
    fn a_frame_is_only_a_frame() {
        let mut floating = Floating::new().unwrap();
        floating.frame(120.0, 48.0, 1.0);
        let all = pixels(&floating);
        assert_eq!((all.len(), all[24 * 120 + 60]), (120 * 48, 0), "nothing in the middle");
        assert!(all[24 * 120 + 2] >> 24 > 100, "something at the edge");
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
