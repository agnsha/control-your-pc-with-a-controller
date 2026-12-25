use model::Vec2;

/// Which directions of tilting are turned around.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Flip {
    /// The pointer goes where the front of the controller goes.
    #[default]
    Off,
    /// Left and right are swapped.
    LeftRight,
    /// Up and down are swapped.
    UpDown,
    /// Both are swapped.
    Both,
}

impl Flip {
    /// Every choice, in the order the menu goes through them.
    pub const ALL: [Self; 4] = [Self::Off, Self::LeftRight, Self::UpDown, Self::Both];

    /// Its name in the menu and in the file.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::LeftRight => "left-right",
            Self::UpDown => "up-down",
            Self::Both => "both",
        }
    }

    /// Turns a movement around.
    #[must_use]
    pub fn turn(self, moved: Vec2) -> Vec2 {
        let sign = |flipped: bool| if flipped { -1.0 } else { 1.0 };
        Vec2::new(
            moved.x * sign(matches!(self, Self::LeftRight | Self::Both)),
            moved.y * sign(matches!(self, Self::UpDown | Self::Both)),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flipping_turns_around_only_what_it_says() {
        let moved = Vec2::new(1.0, 2.0);
        let turned = Flip::ALL.map(|f| f.turn(moved));
        assert_eq!(turned, [moved, Vec2::new(-1.0, 2.0), Vec2::new(1.0, -2.0), Vec2::new(-1.0, -2.0)]);
    }
}
