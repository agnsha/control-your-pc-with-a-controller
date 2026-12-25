//! When to look at the screen again.

use model::Target;
use model::tuning::looking as tune;
use std::sync::Arc;

/// Decides when it is time for a new look, from what the person does.
#[derive(Clone, Debug, Default)]
pub struct When {
    due_us: Option<u64>,
    looked_us: u64,
    used_us: u64,
    /// What was known at the last look, unless something happened since.
    last: Option<Arc<[Target]>>,
    /// Looks in a row that brought nothing new.
    same: usize,
}

impl When {
    /// The screen changed or is about to: a click, a key, another window.
    pub fn changed(&mut self, now_us: u64) {
        self.forget();
        self.due_us = Some(now_us + tune::AFTER_CHANGE_US);
    }

    /// The page is moving. Looking waits until it stops.
    pub fn scrolled(&mut self, now_us: u64) {
        self.forget();
        self.due_us = Some(now_us + tune::AFTER_SCROLL_US);
    }

    /// The controller is in somebody's hands.
    pub fn used(&mut self, now_us: u64) {
        if now_us.saturating_sub(self.used_us) > tune::RESTS_AFTER_US {
            // Back after a break: whatever is known is old.
            self.forget();
            self.due_us = Some(now_us);
        }
        self.used_us = now_us;
    }

    /// What is known when a look is asked for. While that stays the same,
    /// the looks come further apart.
    pub fn found(&mut self, targets: Arc<[Target]>) {
        let same = self.last.as_ref() == Some(&targets);
        self.same = if same { (self.same + 1).min(tune::EVERY_US.len() - 1) } else { 0 };
        self.last = Some(targets);
    }

    /// Something happened, so looking is quick again.
    fn forget(&mut self) {
        self.last = None;
        self.same = 0;
    }

    /// Has the controller been left alone for a while?
    #[must_use]
    pub const fn resting(&self, now_us: u64) -> bool {
        now_us.saturating_sub(self.used_us) > tune::RESTS_AFTER_US
    }

    /// Is it time? Says yes once.
    pub fn due(&mut self, now_us: u64) -> bool {
        let in_use = !self.resting(now_us);
        let due = self.due_us.map_or_else(
            || in_use && now_us.saturating_sub(self.looked_us) >= tune::EVERY_US[self.same],
            |due| now_us >= due,
        );
        if due {
            self.due_us = None;
            self.looked_us = now_us;
        }
        due
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: u64 = 1_000_000;

    /// Milliseconds at which it looked, checked every ten.
    fn looks(when: &mut When, from_us: u64, to_us: u64, using: bool) -> Vec<u64> {
        (from_us / 10_000..to_us / 10_000)
            .map(|t| t * 10_000)
            .filter(|t| {
                if using {
                    when.used(*t);
                }
                when.due(*t)
            })
            .map(|t| t / 1_000)
            .collect()
    }

    #[test]
    fn it_looks_now_and_then_while_in_use_and_rests_afterwards() {
        let mut when = When::default();
        let busy = looks(&mut when, 10 * S, 14 * S, true);
        assert_eq!(busy.first(), Some(&10_000), "at once after a break");
        assert!((5..=7).contains(&busy.len()), "{busy:?}");
        assert!(looks(&mut when, 18 * S, 60 * S, false).is_empty());
    }

    #[test]
    fn a_click_brings_a_look_soon_after() {
        let mut when = When::default();
        looks(&mut when, 10 * S, 11 * S, true);
        when.changed(11 * S);
        assert_eq!(looks(&mut when, 11 * S, 11 * S + S / 2, true), [11_120]);
    }

    /// Milliseconds at which it looked, with somebody steering all the time
    /// over a page that shows `page`.
    fn steer(when: &mut When, from_us: u64, to_us: u64, page: &Arc<[Target]>) -> Vec<u64> {
        (from_us / 10_000..to_us / 10_000)
            .map(|t| t * 10_000)
            .filter(|t| {
                when.used(*t);
                let due = when.due(*t);
                if due {
                    when.found(Arc::clone(page));
                }
                due
            })
            .map(|t| t / 1_000)
            .collect()
    }

    #[test]
    fn a_page_that_stays_the_same_is_looked_at_less_often() {
        let (mut when, page) = (When::default(), Arc::from([]));
        assert_eq!(
            steer(&mut when, 10 * S, 19 * S, &page),
            [10_000, 10_700, 12_200, 13_700, 15_200, 16_700, 18_200]
        );
        // A click: quick again, and slow again only when nothing came of it.
        when.changed(19 * S);
        assert_eq!(steer(&mut when, 19 * S, 23 * S, &page), [19_120, 19_820, 21_320, 22_820]);
        // Something new on the page: quick again, too.
        let button = Target::new(model::Area::new(0.0, 0.0, 10.0, 10.0), model::TargetKind::Click);
        assert_eq!(steer(&mut when, 23 * S, 27 * S, &Arc::from([button])), [24_320, 25_020, 26_520]);
    }

    #[test]
    fn while_a_page_scrolls_it_waits() {
        let mut when = When::default();
        looks(&mut when, 10 * S, 11 * S, true);
        let during: usize = (0..200)
            .map(|i| 11 * S + i * 10_000)
            .filter(|t| {
                when.scrolled(*t);
                when.due(*t)
            })
            .count();
        assert_eq!(during, 0);
        assert_eq!(looks(&mut when, 13 * S, 13 * S + S / 2, true).len(), 1);
    }
}
