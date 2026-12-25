//! Colours, letters and distances, in one place.

/// A colour from red, green, blue and how solid it is, 0 to 255.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Ink {
    pub(crate) r: u8,
    pub(crate) g: u8,
    pub(crate) b: u8,
    pub(crate) a: u8,
}

/// A colour from its web code.
const fn rgb(code: u32) -> Ink {
    Ink { r: (code >> 16) as u8, g: (code >> 8) as u8, b: code as u8, a: 255 }
}

/// The same, this solid.
const fn rgba(code: u32, a: u8) -> Ink {
    let ink = rgb(code);
    Ink { a, ..ink }
}

impl Ink {
    /// The same colour, this solid, from 0 to 1.
    pub(crate) fn fade(self, share: f32) -> Self {
        Self { a: (f32::from(self.a) * share.clamp(0.0, 1.0)).round() as u8, ..self }
    }

    /// A colour on the way to another one.
    pub(crate) fn mix(self, other: Self, share: f32) -> Self {
        let t = share.clamp(0.0, 1.0);
        let part = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * t).round() as u8;
        Self {
            r: part(self.r, other.r),
            g: part(self.g, other.g),
            b: part(self.b, other.b),
            a: part(self.a, other.a),
        }
    }

    /// Red, green and blue.
    pub(crate) const fn rgb(self) -> [u8; 3] {
        [self.r, self.g, self.b]
    }

    /// Dark letters look thinner than light ones and get a little more.
    pub(crate) fn is_dark(self) -> bool {
        u32::from(self.r) * 3 + u32::from(self.g) * 6 + u32::from(self.b) < 1_100
    }
}

/// All colours of one look.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Theme {
    pub(crate) dark: bool,
    /// Behind everything.
    pub(crate) back: Ink,
    /// Behind the list of pages.
    pub(crate) side: Ink,
    /// Groups of things.
    pub(crate) card: Ink,
    /// Things on a group that can be pressed.
    pub(crate) raised: Ink,
    /// The same with the pointer on it.
    pub(crate) raised_over: Ink,
    /// Sliders and switches that are off.
    pub(crate) groove: Ink,
    pub(crate) line: Ink,
    pub(crate) text: Ink,
    pub(crate) soft: Ink,
    pub(crate) faint: Ink,
    pub(crate) accent: Ink,
    /// Behind something chosen.
    pub(crate) tint: Ink,
    pub(crate) on_accent: Ink,
    pub(crate) good: Ink,
    pub(crate) amber: Ink,
    pub(crate) wrong: Ink,
    pub(crate) violet: Ink,
    pub(crate) knob: Ink,
    pub(crate) shadow: Ink,
    /// Over the page while something is open in front of it.
    pub(crate) dim: Ink,
    /// The light edge at the top of dark things.
    pub(crate) shine: Ink,
    /// The controller in the picture.
    pub(crate) pad: [Ink; 2],
    pub(crate) pad_key: Ink,
    pub(crate) pad_hole: Ink,
}

pub(crate) const DARK: Theme = Theme {
    dark: true,
    back: rgb(0x16171A),
    side: rgb(0x1C1D21),
    card: rgb(0x222328),
    raised: rgb(0x303239),
    raised_over: rgb(0x3A3D45),
    groove: rgb(0x3A3C44),
    line: rgba(0xFFFFFF, 18),
    text: rgb(0xF4F5F7),
    soft: rgb(0xA6AAB4),
    faint: rgb(0x7A7F8B),
    accent: rgb(0x3E8BFF),
    tint: rgba(0x3E8BFF, 46),
    on_accent: rgb(0xFFFFFF),
    good: rgb(0x34C76B),
    amber: rgb(0xFFAE33),
    wrong: rgb(0xFF5D52),
    violet: rgb(0x9B7BFF),
    knob: rgb(0xFFFFFF),
    shadow: rgba(0x000000, 120),
    dim: rgba(0x08090B, 120),
    shine: rgba(0xFFFFFF, 26),
    pad: [rgb(0x43464F), rgb(0x2B2D34)],
    pad_key: rgb(0x1E2025),
    pad_hole: rgb(0x17181C),
};

pub(crate) const LIGHT: Theme = Theme {
    dark: false,
    back: rgb(0xF4F5F7),
    side: rgb(0xEAECEF),
    card: rgb(0xFFFFFF),
    raised: rgb(0xEEF0F3),
    raised_over: rgb(0xE4E7EB),
    groove: rgb(0xD9DCE2),
    line: rgba(0x0B1020, 20),
    text: rgb(0x16181D),
    soft: rgb(0x5C626E),
    faint: rgb(0x868C98),
    accent: rgb(0x1F6FEB),
    tint: rgba(0x1F6FEB, 30),
    on_accent: rgb(0xFFFFFF),
    good: rgb(0x1FA453),
    amber: rgb(0xE08600),
    wrong: rgb(0xDE3B30),
    violet: rgb(0x7450E8),
    knob: rgb(0xFFFFFF),
    shadow: rgba(0x1A2233, 44),
    dim: rgba(0x2A3142, 70),
    shine: rgba(0xFFFFFF, 0),
    pad: [rgb(0xFFFFFF), rgb(0xDDE1E8)],
    pad_key: rgb(0x3A3F4B),
    pad_hole: rgb(0xC3C8D2),
};

/// Which cut of the font.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Weight {
    Regular,
    Medium,
    Bold,
    /// Only for large words.
    Display,
}

/// How a line of text looks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Type {
    pub(crate) size: f32,
    pub(crate) weight: Weight,
    /// Space between letters, as a share of the size.
    pub(crate) track: f32,
}

const fn face(size: f32, weight: Weight, track: f32) -> Type {
    Type { size, weight, track }
}

pub(crate) const HUGE: Type = face(44.0, Weight::Display, -0.022);
pub(crate) const TITLE: Type = face(28.0, Weight::Display, -0.018);
pub(crate) const HEAD: Type = face(19.0, Weight::Bold, -0.014);
pub(crate) const NAME: Type = face(15.0, Weight::Medium, -0.006);
pub(crate) const STRONG: Type = face(15.0, Weight::Bold, -0.006);
pub(crate) const BODY: Type = face(15.0, Weight::Regular, -0.006);
pub(crate) const SMALL: Type = face(13.0, Weight::Regular, 0.0);
pub(crate) const LABEL: Type = face(13.0, Weight::Medium, 0.0);
