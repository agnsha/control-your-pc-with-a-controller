/// Something that happens once when it starts and again while it is held.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Repeat<T> {
    held: Option<T>,
    again_at_us: u64,
}

impl<T> Default for Repeat<T> {
    fn default() -> Self {
        Self { held: None, again_at_us: 0 }
    }
}

impl<T: Copy + PartialEq> Repeat<T> {
    /// `now` is what is held in this reading. Returns it when it is due.
    pub(crate) fn step(&mut self, now: Option<T>, time_us: u64, after_us: u64, every_us: u64) -> Option<T> {
        let started = self.held != now;
        self.held = now;
        let what = now?;
        if started {
            self.again_at_us = time_us + after_us;
            return Some(what);
        }
        if time_us < self.again_at_us {
            return None;
        }
        self.again_at_us = time_us + every_us;
        Some(what)
    }

    /// True while something is held.
    pub(crate) const fn is_running(&self) -> bool {
        self.held.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_fires_at_once_then_after_a_pause_then_steadily() {
        let mut repeat = Repeat::default();
        let mut at = Vec::new();
        for ms in 0..100_u64 {
            if repeat.step(Some('x'), ms, 40, 10).is_some() {
                at.push(ms);
            }
        }
        assert_eq!(at, [0, 40, 50, 60, 70, 80, 90]);
    }

    #[test]
    fn a_change_starts_again_and_letting_go_stops() {
        let mut repeat = Repeat::default();
        assert_eq!(repeat.step(Some(1), 0, 40, 10), Some(1));
        assert_eq!(repeat.step(Some(2), 5, 40, 10), Some(2));
        assert_eq!(repeat.step(None, 100, 40, 10), None);
        assert_eq!(repeat.step(Some(2), 101, 40, 10), Some(2));
    }
}
