//! The settings file: plain text, one setting a line.

use brain::Preferences;
use model::tuning::typing;
use support::Flip;

/// What the person can change.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    /// Speeds, and whether the pointer locks on.
    pub brain: Preferences,
    /// Aiming the other way round.
    pub flip: Flip,
    /// Ticks and buzzes.
    pub rumble: bool,
    /// Switch off by itself while a game is in front.
    pub leave_games_alone: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self { brain: Preferences::default(), flip: Flip::Off, rumble: true, leave_games_alone: true }
    }
}

/// Slowest and fastest that can be set, times the usual speed.
const SPEEDS: std::ops::RangeInclusive<f32> = 0.2..=5.0;

impl Settings {
    /// Writes the file.
    #[must_use]
    pub fn to_text(self) -> String {
        let on = |yes: bool| if yes { "on" } else { "off" };
        [
            "Settings of the controller app. Save this file and they count at once.".to_owned(),
            String::new(),
            format!("lock on to buttons = {}", on(self.brain.lock_on)),
            format!("pointer speed = {}", self.brain.pointer_speed),
            format!("scroll speed = {}", self.brain.scroll_speed),
            String::new(),
            format!("The next one goes from 1 to {}.", typing::DEGREES_PER_KEY.len()),
            format!("aim speed when typing = {}", self.brain.aim_speed + 1),
            String::new(),
            "off, left-right, up-down or both:".to_owned(),
            format!("flip aiming = {}", self.flip.name()),
            String::new(),
            format!("rumble = {}", on(self.rumble)),
            format!("leave games alone = {}", on(self.leave_games_alone)),
            String::new(),
        ]
        .join("\r\n")
    }

    /// Reads the file. Lines without "=" are only words. Settings that are
    /// missing or make no sense keep their last good value, and the numbers of
    /// wrong lines are returned.
    #[must_use]
    pub fn from_text(text: &str, last_good: Self) -> (Self, Vec<usize>) {
        let mut settings = last_good;
        let wrong = text
            .to_lowercase()
            .lines()
            .enumerate()
            .filter_map(|(i, line)| line.split_once('=').map(|(name, value)| (i, name.trim(), value.trim())))
            .filter(|(_, name, value)| settings.take(name, value).is_none())
            .map(|(i, ..)| i + 1)
            .collect();
        (settings, wrong)
    }

    fn take(&mut self, name: &str, value: &str) -> Option<()> {
        let switch = || match value {
            "on" => Some(true),
            "off" => Some(false),
            _ => None,
        };
        // Some languages write 1,5 for 1.5.
        let speed = || value.replace(',', ".").parse().ok().filter(|v| SPEEDS.contains(v));
        match name {
            "lock on to buttons" => self.brain.lock_on = switch()?,
            "pointer speed" => self.brain.pointer_speed = speed()?,
            "scroll speed" => self.brain.scroll_speed = speed()?,
            "aim speed when typing" => {
                let speeds = 1..=typing::DEGREES_PER_KEY.len();
                self.brain.aim_speed = value.parse().ok().filter(|v| speeds.contains(v))? - 1;
            }
            "flip aiming" => self.flip = Flip::ALL.into_iter().find(|f| f.name() == value)?,
            "rumble" => self.rumble = switch()?,
            "leave games alone" => self.leave_games_alone = switch()?,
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
        let settings = Settings {
            brain: Preferences { aim_speed: 4, lock_on: false, pointer_speed: 1.25, scroll_speed: 0.5 },
            flip: Flip::Both,
            rumble: false,
            leave_games_alone: false,
        };
        assert_eq!(Settings::from_text(&settings.to_text(), Settings::default()), (settings, vec![]));
        assert_eq!(
            Settings::from_text(&Settings::default().to_text(), settings),
            (Settings::default(), vec![])
        );
    }

    #[test]
    fn a_mistake_keeps_the_last_good_value() {
        let slow = Settings {
            brain: Preferences { pointer_speed: 0.5, ..Preferences::default() },
            ..Settings::default()
        };
        assert_eq!(Settings::from_text("pointer speed = fast", slow), (slow, vec![1]));
        assert_eq!(Settings::from_text("", slow), (slow, vec![]));
    }

    #[test]
    fn a_wrong_line_is_named_and_the_rest_still_counts() {
        let text = "hello\npointer speed = 900\nscroll speed = 1,5\nrumble = perhaps\naim speed when typing = 0\nx = 1";
        let (settings, wrong) = Settings::from_text(text, Settings::default());
        assert_eq!(settings.brain.scroll_speed, 1.5);
        assert_eq!(settings, Settings { brain: settings.brain, ..Settings::default() });
        assert_eq!(wrong, [2, 4, 5, 6]);
    }

    #[test]
    fn capital_letters_make_no_difference() {
        let (settings, wrong) = Settings::from_text("Rumble = Off\nFLIP AIMING = Both", Settings::default());
        assert_eq!((settings.rumble, settings.flip, wrong), (false, Flip::Both, vec![]));
    }
}
