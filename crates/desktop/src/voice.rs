//! What Windows' voice typing needs, and following whether it listens.

use std::time::{Duration, Instant};

/// Something that voice typing needs and that is not there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Missing {
    /// Windows is older than voice typing.
    NewerWindows,
    /// There is no microphone.
    Microphone,
    /// The privacy settings keep programs from hearing anything.
    Permission,
    /// Speech recognition over the internet was never switched on.
    OnlineSpeech,
}

/// The first Windows 10 with voice typing in it.
const FIRST_BUILD: u32 = 16_299;

/// Works out the first thing that is missing. What can't be found out counts
/// as there.
#[must_use]
pub fn missing(
    build: Option<u32>,
    microphones: u32,
    allowed: bool,
    online_speech: Option<bool>,
) -> Option<Missing> {
    if build.is_some_and(|b| b < FIRST_BUILD) {
        Some(Missing::NewerWindows)
    } else if microphones == 0 {
        Some(Missing::Microphone)
    } else if !allowed {
        Some(Missing::Permission)
    } else if online_speech == Some(false) {
        Some(Missing::OnlineSpeech)
    } else {
        None
    }
}

/// Follows one round of speaking.
#[derive(Clone, Debug)]
pub struct Listening {
    /// Who used the microphone before.
    others: Vec<String>,
    asked: Instant,
    heard: bool,
    /// Since when it should be over.
    ending: Option<Instant>,
}

/// How long Windows may take to begin.
const PATIENCE: Duration = Duration::from_millis(3_500);

/// How long it may take to end.
const ENDS_WITHIN: Duration = Duration::from_millis(1_800);

/// What to believe about it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hears {
    /// It takes a moment to begin.
    NotYet,
    /// Windows listens.
    Yes,
    /// It never began.
    Never,
    /// It has ended.
    NoLonger,
    /// It was told to stop and goes on.
    Still,
    /// Windows does not tell.
    Unknown,
}

impl Listening {
    /// Voice typing was just asked for. `others` use the microphone already.
    #[must_use]
    pub fn begin(others: Option<Vec<String>>, now: Instant) -> Self {
        Self { others: others.unwrap_or_default(), asked: now, heard: false, ending: None }
    }

    /// The person wants it to end.
    pub const fn end(&mut self, now: Instant) {
        self.ending = Some(now);
    }

    /// Takes in who uses the microphone now.
    pub fn look(&mut self, users: Option<&[String]>, now: Instant) -> Hears {
        let Some(users) = users else { return Hears::Unknown };
        let listens = users.iter().any(|user| !self.others.contains(user));
        if let Some(since) = self.ending {
            return match (listens, now.duration_since(since) < ENDS_WITHIN) {
                (false, _) => Hears::NoLonger,
                (true, true) => Hears::NotYet,
                (true, false) => Hears::Still,
            };
        }
        match (listens, self.heard) {
            (true, _) => {
                self.heard = true;
                Hears::Yes
            }
            (false, true) => Hears::NoLonger,
            (false, false) if now.duration_since(self.asked) < PATIENCE => Hears::NotYet,
            (false, false) => Hears::Never,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_thing_that_is_missing_is_named() {
        assert_eq!(missing(Some(26_100), 1, true, Some(true)), None);
        assert_eq!(missing(None, 1, true, None), None, "not knowing is no reason to say no");
        assert_eq!(missing(Some(15_063), 0, false, None), Some(Missing::NewerWindows));
        assert_eq!(missing(Some(19_045), 0, false, Some(false)), Some(Missing::Microphone));
        assert_eq!(missing(Some(19_045), 2, false, Some(false)), Some(Missing::Permission));
        assert_eq!(missing(Some(19_045), 2, true, Some(false)), Some(Missing::OnlineSpeech));
    }

    #[test]
    fn listening_begins_a_moment_later_and_ends_by_itself() {
        let start = Instant::now();
        let after = |ms| start + Duration::from_millis(ms);
        let users = |names: &[&str]| names.iter().map(|n| (*n).to_owned()).collect::<Vec<_>>();
        let mut round = Listening::begin(Some(users(&["Teams"])), start);
        assert_eq!(round.look(Some(&users(&["Teams"])), after(100)), Hears::NotYet);
        assert_eq!(round.look(Some(&users(&["Teams", "Windows"])), after(900)), Hears::Yes);
        assert_eq!(round.look(Some(&users(&["Teams"])), after(9_000)), Hears::NoLonger);
        let mut round = Listening::begin(Some(vec![]), start);
        assert_eq!(round.look(Some(&users(&["Windows"])), after(500)), Hears::Yes);
        round.end(after(1_000));
        assert_eq!(round.look(Some(&users(&["Windows"])), after(1_200)), Hears::NotYet);
        assert_eq!(round.look(Some(&users(&["Windows"])), after(4_000)), Hears::Still);
        assert_eq!(round.look(Some(&[]), after(5_000)), Hears::NoLonger);
        let mut round = Listening::begin(None, start);
        assert_eq!(round.look(None, after(9_000)), Hears::Unknown);
        assert_eq!(round.look(Some(&[]), after(9_000)), Hears::Never);
    }
}
