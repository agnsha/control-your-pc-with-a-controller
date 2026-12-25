//! Colours and text sizes, in one place.

use tiny_skia::Color;

/// A colour from its red, green and blue, 0 to 255.
const fn rgb(r: u8, g: u8, b: u8) -> Ink {
    Ink { r, g, b, a: 255 }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Ink {
    pub(crate) r: u8,
    pub(crate) g: u8,
    pub(crate) b: u8,
    pub(crate) a: u8,
}

impl Ink {
    pub(crate) const fn fade(self, a: u8) -> Self {
        Self { a, ..self }
    }

    pub(crate) fn color(self) -> Color {
        Color::from_rgba8(self.r, self.g, self.b, self.a)
    }
}

pub(crate) const BACKGROUND: Ink = rgb(22, 24, 28);
pub(crate) const PANEL: Ink = rgb(31, 34, 40);
pub(crate) const KEY: Ink = rgb(44, 48, 56);
pub(crate) const KEY_QUIET: Ink = rgb(36, 39, 46);
pub(crate) const TEXT: Ink = rgb(236, 238, 242);
pub(crate) const TEXT_SOFT: Ink = rgb(163, 170, 182);
pub(crate) const TEXT_FAINT: Ink = rgb(116, 123, 136);
pub(crate) const ACCENT: Ink = rgb(110, 178, 255);
pub(crate) const ON_ACCENT: Ink = rgb(10, 22, 38);
pub(crate) const WRONG: Ink = rgb(255, 122, 112);
pub(crate) const AMBER: Ink = rgb(246, 190, 92);
pub(crate) const GOOD: Ink = rgb(126, 214, 148);

pub(crate) const SIZE_BIG: f32 = 72.0;
pub(crate) const SIZE_TITLE: f32 = 30.0;
pub(crate) const SIZE_PHRASE: f32 = 32.0;
pub(crate) const SIZE_KEY: f32 = 25.0;
pub(crate) const SIZE_BODY: f32 = 18.0;
pub(crate) const SIZE_SMALL: f32 = 15.0;
