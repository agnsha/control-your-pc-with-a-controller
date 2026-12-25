use model::tuning::typing as tune;

/// What a trigger or button did in this reading.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Edge {
    None,
    Down,
    Up,
}

/// A trigger with a light pull and a full pull.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Trigger {
    down: bool,
    /// When the light pull began, or when the press did.
    touched_us: Option<u64>,
    pressed_us: Option<u64>,
}

impl Trigger {
    pub(crate) fn step(&mut self, travel: f32, time_us: u64) -> Edge {
        if travel < tune::TRIGGER_TOUCHED {
            self.touched_us = None;
        } else if self.touched_us.is_none() {
            self.touched_us = Some(time_us);
        }
        if !self.down && travel >= tune::TRIGGER_PRESS {
            self.down = true;
            self.pressed_us = Some(time_us);
            Edge::Down
        } else if self.down && travel < tune::TRIGGER_RELEASE {
            self.down = false;
            Edge::Up
        } else {
            Edge::None
        }
    }

    /// Starts as it finds the trigger, so a held one is not a new press.
    pub(crate) fn resume(travel: f32) -> Self {
        Self { down: travel >= tune::TRIGGER_RELEASE, touched_us: None, pressed_us: None }
    }

    pub(crate) const fn is_down(&self) -> bool {
        self.down
    }

    /// True while pressing is likely to shake the aim.
    pub(crate) fn steadies(&self, time_us: u64) -> bool {
        let within = |since: Option<u64>, limit| since.is_some_and(|t| time_us.saturating_sub(t) < limit);
        if self.down {
            within(self.pressed_us, tune::JOLT_US)
        } else {
            within(self.touched_us, tune::STEADY_US)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_finger_resting_near_the_press_point_does_not_chatter() {
        let mut trigger = Trigger::default();
        let edges: Vec<Edge> =
            [0.2, 0.51, 0.48, 0.52, 0.4, 0.51, 0.3].iter().map(|t| trigger.step(*t, 0)).collect();
        assert_eq!(
            edges,
            [Edge::None, Edge::Down, Edge::None, Edge::None, Edge::None, Edge::None, Edge::Up]
        );
    }

    #[test]
    fn a_light_pull_steadies_only_for_a_moment() {
        let mut trigger = Trigger::default();
        assert!(!trigger.steadies(0));
        trigger.step(0.2, 1_000);
        assert!(trigger.steadies(1_000));
        assert!(trigger.steadies(200_000));
        assert!(!trigger.steadies(1_000 + tune::STEADY_US));
    }

    #[test]
    fn a_press_steadies_only_until_its_jolt_is_over() {
        let mut trigger = Trigger::default();
        trigger.step(1.0, 1_000);
        assert!(trigger.steadies(20_000));
        assert!(!trigger.steadies(1_000 + tune::JOLT_US));
    }

    #[test]
    fn a_trigger_held_from_before_is_not_a_new_press() {
        let mut trigger = Trigger::resume(1.0);
        assert_eq!(trigger.step(1.0, 0), Edge::None);
        assert_eq!(trigger.step(0.0, 1), Edge::Up);
        assert_eq!(trigger.step(1.0, 2), Edge::Down);
    }
}
