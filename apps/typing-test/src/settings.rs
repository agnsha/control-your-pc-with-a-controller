//! The settings file: plain text, one setting a line.

use model::Vec2;

/// What the person can change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
    /// Place in the list of aim speeds, from 0.
    pub aim_speed: u32,
    /// Aiming the other way round, for hands that expect it.
    pub flip: Flip,
    /// Who is typing, from 1.
    pub person: u32,
    /// Keep recordings of controller movements.
    pub save_movements: bool,
}

/// Which directions of tilting are turned around.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Flip {
    /// The pointer goes where the front of the controller goes.
    #[default]
    Off,
    LeftRight,
    UpDown,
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

impl Default for Settings {
    fn default() -> Self {
        Self {
            aim_speed: model::tuning::typing::DEFAULT_AIM_SPEED as u32,
            flip: Flip::Off,
            person: 1,
            save_movements: false,
        }
    }
}

impl Settings {
    /// Writes the file.
    #[must_use]
    pub fn to_text(self) -> String {
        format!(
            "aim speed = {}\r\nflip aiming = {}\r\nperson = {}\r\nsave movements = {}\r\n",
            self.aim_speed + 1,
            self.flip.name(),
            self.person,
            if self.save_movements { "on" } else { "off" }
        )
    }

    /// Reads the file. Lines that make no sense keep their usual value, and
    /// their numbers are returned so the person can be told.
    #[must_use]
    pub fn from_text(text: &str) -> (Self, Vec<usize>) {
        let mut settings = Self::default();
        let mut wrong = Vec::new();
        for (i, line) in text.lines().enumerate().filter(|(_, l)| !l.trim().is_empty()) {
            if settings.take_line(line).is_none() {
                wrong.push(i + 1);
            }
        }
        (settings, wrong)
    }

    fn take_line(&mut self, line: &str) -> Option<()> {
        let speeds = model::tuning::typing::DEGREES_PER_KEY.len() as u32;
        let (name, value) = line.split_once('=')?;
        let value = value.trim();
        match name.trim() {
            "aim speed" => {
                self.aim_speed = value.parse().ok().filter(|v| (1..=speeds).contains(v))? - 1;
            }
            "flip aiming" => self.flip = Flip::ALL.into_iter().find(|f| f.name() == value)?,
            "person" => self.person = value.parse().ok().filter(|v| *v > 0)?,
            "save movements" => {
                self.save_movements = match value {
                    "on" => true,
                    "off" => false,
                    _ => return None,
                }
            }
            _ => return None,
        }
        Some(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_read_back_as_they_were_written() {
        let settings = Settings { aim_speed: 4, flip: Flip::UpDown, person: 3, save_movements: true };
        assert_eq!(Settings::from_text(&settings.to_text()), (settings, vec![]));
    }

    #[test]
    fn a_wrong_line_is_named_and_the_rest_still_counts() {
        let (settings, wrong) =
            Settings::from_text("aim speed = 9\nperson = 2\nsave movements = maybe\nhello\n");
        assert_eq!(settings, Settings { person: 2, ..Settings::default() });
        assert_eq!(wrong, [1, 3, 4]);
    }

    #[test]
    fn flipping_turns_around_only_what_it_says() {
        let moved = Vec2::new(1.0, 2.0);
        let turned = Flip::ALL.map(|f| f.turn(moved));
        assert_eq!(turned, [moved, Vec2::new(-1.0, 2.0), Vec2::new(1.0, -2.0), Vec2::new(-1.0, -2.0)]);
    }

    #[test]
    fn an_empty_file_means_the_usual_settings() {
        assert_eq!(Settings::from_text(""), (Settings::default(), vec![]));
    }
}
