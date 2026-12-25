use crate::Vec2;

/// A rectangle on the desktop, in pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Area {
    /// Top left corner.
    pub min: Vec2,
    /// Bottom right corner.
    pub max: Vec2,
}

impl Area {
    /// From its left, top, right and bottom edges.
    #[must_use]
    pub const fn new(left: f32, top: f32, right: f32, bottom: f32) -> Self {
        Self { min: Vec2::new(left, top), max: Vec2::new(right, bottom) }
    }

    /// The middle.
    #[must_use]
    pub fn middle(self) -> Vec2 {
        self.min.lerp(self.max, 0.5)
    }

    /// Width and height.
    #[must_use]
    pub fn size(self) -> Vec2 {
        self.max - self.min
    }

    /// Is the point inside?
    #[must_use]
    pub fn contains(self, at: Vec2) -> bool {
        at.x >= self.min.x && at.x < self.max.x && at.y >= self.min.y && at.y < self.max.y
    }

    /// The nearest point inside.
    #[must_use]
    pub fn keep_inside(self, at: Vec2) -> Vec2 {
        // The last pixel still belongs to it, the edge after that does not.
        let within = |v: f32, low: f32, high: f32| v.min(high - 1.0).max(low);
        Vec2::new(within(at.x, self.min.x, self.max.x), within(at.y, self.min.y, self.max.y))
    }
}

/// What a target is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TargetKind {
    /// Buttons, links, check boxes, tabs and menu lines.
    Click,
    /// A place to type.
    Text,
    /// A list or page that scrolls.
    Scroll,
}

/// The usual way to mix numbers into one.
const FNV_START: u64 = 0xCBF2_9CE4_8422_2325;
const FNV_TIMES: u64 = 0x0000_0100_0000_01B3;

/// Something on screen worth pointing at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Target {
    /// Where it is.
    pub area: Area,
    /// What it is for.
    pub kind: TargetKind,
    /// It belongs to the window in front.
    pub in_front: bool,
    /// Tells it from other things in the same program, and stays the same
    /// from one look to the next. Made from sizes and places only.
    pub mark: u64,
    /// How likely somebody wants it, going by what it looks like. Zero is as
    /// likely as anything, and one more is about three times as likely.
    pub likely: f32,
}

impl Target {
    /// Something in the window in front. Its mark is made from its place.
    #[must_use]
    pub fn new(area: Area, kind: TargetKind) -> Self {
        Self { area, kind, in_front: true, mark: Self::mark_of(area, kind, Area::default()), likely: 0.0 }
    }

    /// One number from the letters of a name, and zero for no name.
    #[must_use]
    pub fn mix(letters: &[u16]) -> u64 {
        let mixed = |all: u64, letter: &u16| (all ^ u64::from(*letter)).wrapping_mul(FNV_TIMES);
        if letters.is_empty() { 0 } else { letters.iter().fold(FNV_START, mixed).max(1) }
    }

    /// The mark of a thing that its program has a name for. It stays the same
    /// when the page scrolls or the window changes.
    #[must_use]
    pub fn mark_named(name: u64, kind: TargetKind, size: Vec2) -> u64 {
        let high = (size.y / 12.0).round() as u64;
        ((name ^ kind as u64).wrapping_mul(FNV_TIMES) ^ high).wrapping_mul(FNV_TIMES)
    }

    /// The mark of a thing in a window. Small shifts do not change it.
    #[must_use]
    pub fn mark_of(area: Area, kind: TargetKind, window: Area) -> u64 {
        const STEP: f32 = 12.0;
        let place = area.min - window.min;
        let size = area.size();
        [place.x, place.y, size.x, size.y]
            .into_iter()
            .map(|v| (v / STEP).round() as i64)
            .fold(FNV_START ^ kind as u64, |all, part| (all ^ part.cast_unsigned()).wrapping_mul(FNV_TIMES))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_point_outside_is_brought_to_the_last_pixel_inside() {
        let area = Area::new(0.0, 0.0, 100.0, 50.0);
        assert_eq!(area.keep_inside(Vec2::new(-5.0, 80.0)), Vec2::new(0.0, 49.0));
        assert_eq!(area.keep_inside(Vec2::new(100.0, 10.0)), Vec2::new(99.0, 10.0));
        assert!(area.contains(area.keep_inside(Vec2::new(1e9, 1e9))));
    }

    #[test]
    fn a_named_thing_keeps_its_mark_wherever_it_goes() {
        let name = |text: &str| Target::mix(&text.encode_utf16().collect::<Vec<_>>());
        let size = Vec2::new(90.0, 30.0);
        let mark = |text| Target::mark_named(name(text), TargetKind::Click, size);
        assert_eq!(name(""), 0);
        assert_eq!(mark("send"), mark("send"));
        assert_ne!(mark("send"), mark("sent"));
    }
}
