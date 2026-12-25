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

/// Something on screen worth pointing at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Target {
    /// Where it is.
    pub area: Area,
    /// What it is for.
    pub kind: TargetKind,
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
}
