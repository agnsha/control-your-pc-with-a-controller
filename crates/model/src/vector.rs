use std::ops::{Add, AddAssign, Mul, Sub};

/// A point or movement on a flat surface. `y` grows downwards, like a screen.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec2 {
    /// Right is positive.
    pub x: f32,
    /// Down is positive.
    pub y: f32,
}

impl Vec2 {
    /// No movement, or the top-left corner.
    pub const ZERO: Self = Self { x: 0.0, y: 0.0 };

    /// Builds a point.
    #[must_use]
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    /// Distance from the origin.
    #[must_use]
    pub fn length(self) -> f32 {
        self.x.hypot(self.y)
    }

    /// Straight-line distance to another point.
    #[must_use]
    pub fn distance(self, other: Self) -> f32 {
        (self - other).length()
    }

    /// Dot product.
    #[must_use]
    pub fn dot(self, other: Self) -> f32 {
        self.x * other.x + self.y * other.y
    }

    /// The point `t` of the way from here to `other`.
    #[must_use]
    pub fn lerp(self, other: Self, t: f32) -> Self {
        self + (other - self) * t
    }

    /// Distance to the nearest point of the line from `a` to `b`.
    #[must_use]
    pub fn distance_to_line(self, a: Self, b: Self) -> f32 {
        let along = b - a;
        let len2 = along.dot(along);
        if len2 <= f32::EPSILON {
            return self.distance(a);
        }
        let t = ((self - a).dot(along) / len2).clamp(0.0, 1.0);
        self.distance(a.lerp(b, t))
    }

    /// True when both parts are ordinary numbers.
    #[must_use]
    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite()
    }
}

impl Add for Vec2 {
    type Output = Self;
    fn add(self, o: Self) -> Self {
        Self::new(self.x + o.x, self.y + o.y)
    }
}
impl Sub for Vec2 {
    type Output = Self;
    fn sub(self, o: Self) -> Self {
        Self::new(self.x - o.x, self.y - o.y)
    }
}
impl Mul<f32> for Vec2 {
    type Output = Self;
    fn mul(self, k: f32) -> Self {
        Self::new(self.x * k, self.y * k)
    }
}
impl AddAssign for Vec2 {
    fn add_assign(&mut self, o: Self) {
        *self = *self + o;
    }
}

/// A direction or turning rate in the controller's own space.
///
/// Held flat: `x` points right, `y` points up, `z` points at the player.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec3 {
    /// Right.
    pub x: f32,
    /// Up.
    pub y: f32,
    /// Towards the player.
    pub z: f32,
}

impl Vec3 {
    /// All zero.
    pub const ZERO: Self = Self { x: 0.0, y: 0.0, z: 0.0 };

    /// Builds a vector.
    #[must_use]
    pub const fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }

    /// Length of the vector.
    #[must_use]
    pub fn length(self) -> f32 {
        self.dot(self).sqrt()
    }

    /// Dot product.
    #[must_use]
    pub fn dot(self, o: Self) -> f32 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }

    /// Cross product.
    #[must_use]
    pub fn cross(self, o: Self) -> Self {
        Self::new(
            self.y * o.z - self.z * o.y,
            self.z * o.x - self.x * o.z,
            self.x * o.y - self.y * o.x,
        )
    }

    /// Same direction with length one, or `None` for a zero vector.
    #[must_use]
    pub fn unit(self) -> Option<Self> {
        let len = self.length();
        (len > 1e-6 && len.is_finite()).then(|| self * (1.0 / len))
    }

    /// Smallest of each part.
    #[must_use]
    pub fn min(self, o: Self) -> Self {
        Self::new(self.x.min(o.x), self.y.min(o.y), self.z.min(o.z))
    }

    /// Largest of each part.
    #[must_use]
    pub fn max(self, o: Self) -> Self {
        Self::new(self.x.max(o.x), self.y.max(o.y), self.z.max(o.z))
    }

    /// The biggest of the three parts.
    #[must_use]
    pub fn largest_part(self) -> f32 {
        self.x.max(self.y).max(self.z)
    }

    /// True when all parts are ordinary numbers.
    #[must_use]
    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.z.is_finite()
    }
}

impl Add for Vec3 {
    type Output = Self;
    fn add(self, o: Self) -> Self {
        Self::new(self.x + o.x, self.y + o.y, self.z + o.z)
    }
}
impl Sub for Vec3 {
    type Output = Self;
    fn sub(self, o: Self) -> Self {
        Self::new(self.x - o.x, self.y - o.y, self.z - o.z)
    }
}
impl Mul<f32> for Vec3 {
    type Output = Self;
    fn mul(self, k: f32) -> Self {
        Self::new(self.x * k, self.y * k, self.z * k)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distance_to_a_line_stops_at_its_ends() {
        let (a, b) = (Vec2::new(0.0, 0.0), Vec2::new(4.0, 0.0));
        assert_eq!(Vec2::new(2.0, 3.0).distance_to_line(a, b), 3.0);
        assert_eq!(Vec2::new(7.0, 4.0).distance_to_line(a, b), 5.0);
        assert_eq!(Vec2::new(3.0, 4.0).distance_to_line(a, a), 5.0);
    }

    #[test]
    fn a_zero_vector_has_no_direction() {
        assert_eq!(Vec3::ZERO.unit(), None);
        assert_eq!(Vec3::new(0.0, 2.0, 0.0).unit(), Some(Vec3::new(0.0, 1.0, 0.0)));
    }
}
