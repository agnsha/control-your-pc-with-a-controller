//! Follows one round of speaking, from the button to the typed words. Plain
//! data in and out, so all of it can be tested without a microphone.

/// Where a round stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Phase {
    /// Nothing is going on.
    #[default]
    Idle,
    /// The microphone is open.
    Listening,
    /// What was said is being written down.
    Writing,
}

/// What the microphone and the engine are to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// Forget any earlier round and listen. Answers carry this number.
    Record(u32),
    /// Stop listening and write it down.
    Stop,
    /// Throw it away.
    Cancel,
}

/// One round at a time.
#[derive(Debug, Default)]
pub struct Round {
    phase: Phase,
    number: u32,
    /// What the person wanted last.
    wanted: Option<bool>,
    /// The window that was in front when it began.
    window: usize,
}

impl Round {
    /// Where it stands.
    #[must_use]
    pub const fn phase(&self) -> Phase {
        self.phase
    }

    /// Takes what the person wants: `Some(true)` to be heard, `Some(false)`
    /// to stop speaking, `None` when speaking was closed. Only a change does
    /// something.
    pub fn follow(&mut self, wants: Option<bool>, window: usize) -> Option<Step> {
        if std::mem::replace(&mut self.wanted, wants) == wants {
            return None;
        }
        match (wants, self.phase) {
            (Some(true), _) => {
                self.number = self.number.wrapping_add(1);
                (self.phase, self.window) = (Phase::Listening, window);
                Some(Step::Record(self.number))
            }
            (Some(false), Phase::Listening) => {
                self.phase = Phase::Writing;
                Some(Step::Stop)
            }
            (None, Phase::Listening | Phase::Writing) => {
                self.phase = Phase::Idle;
                Some(Step::Cancel)
            }
            (Some(false), Phase::Idle | Phase::Writing) | (None, Phase::Idle) => None,
        }
    }

    /// Listening stopped by itself. False when that was an old round.
    pub fn stopped(&mut self, number: u32) -> bool {
        let is = number == self.number && self.phase == Phase::Listening;
        if is {
            self.phase = Phase::Writing;
        }
        is
    }

    /// The answer of a round is there. `None` for a round that was thrown
    /// away; else whether the same window is still in front.
    pub fn answered(&mut self, number: u32, window: usize) -> Option<bool> {
        if number != self.number || self.phase == Phase::Idle {
            return None;
        }
        self.phase = Phase::Idle;
        Some(window == self.window)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_button_starts_stops_and_the_words_arrive_in_the_same_window() {
        let mut round = Round::default();
        assert_eq!(round.follow(Some(true), 7), Some(Step::Record(1)));
        assert_eq!(round.follow(Some(true), 9), None, "nothing new");
        assert_eq!(round.follow(Some(false), 9), Some(Step::Stop));
        assert_eq!(round.phase(), Phase::Writing);
        assert_eq!(round.answered(1, 7), Some(true));
        assert_eq!(round.answered(1, 7), None, "once");
        assert_eq!(round.follow(None, 7), None, "nothing to throw away");
        assert_eq!(round.follow(Some(true), 7), Some(Step::Record(2)));
        assert_eq!(round.follow(Some(false), 7), Some(Step::Stop));
        assert_eq!(round.answered(2, 8), Some(false), "another window is in front");
    }

    #[test]
    fn closing_throws_it_away_and_old_answers_do_not_count() {
        let mut round = Round::default();
        round.follow(Some(true), 1);
        assert_eq!(round.follow(None, 1), Some(Step::Cancel));
        assert_eq!(round.answered(1, 1), None);
        round.follow(Some(true), 1);
        round.follow(Some(false), 1);
        assert_eq!(round.follow(Some(true), 1), Some(Step::Record(3)), "again, before the words came");
        assert_eq!(round.answered(2, 1), None);
        assert_eq!(round.follow(None, 1), Some(Step::Cancel));
    }

    #[test]
    fn listening_that_stops_by_itself_is_not_started_again() {
        let mut round = Round::default();
        round.follow(Some(true), 1);
        assert!(!round.stopped(0));
        assert!(round.stopped(1));
        assert_eq!(round.follow(Some(true), 1), None, "the news has not arrived yet");
        assert_eq!(round.follow(Some(false), 1), None);
        assert_eq!(round.answered(1, 1), Some(true));
    }
}
