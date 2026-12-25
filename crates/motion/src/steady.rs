use model::Vec2;
use model::tuning::motion as tune;

/// Calms small, slow movement and leaves fast movement alone.
#[derive(Clone, Debug, Default)]
pub(crate) struct Steady {
    slow: Vec2,
}

impl Steady {
    pub(crate) fn step(&mut self, rate: Vec2, dt: f32) -> Vec2 {
        let speed = rate.length();
        let calmed = if speed < tune::TREMOR_SPEED { rate * (speed / tune::TREMOR_SPEED) } else { rate };
        let direct =
            ((speed - tune::SMOOTH_BELOW) / (tune::DIRECT_ABOVE - tune::SMOOTH_BELOW)).clamp(0.0, 1.0);
        let follow = (dt / tune::SMOOTH_TIME).min(1.0);
        self.slow += (calmed * (1.0 - direct) - self.slow) * follow;
        calmed * direct + self.slow
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Share of a sudden movement that gets through in its first 4 ms.
    fn at_once(speed: f32) -> f32 {
        Steady::default().step(Vec2::new(speed, 0.0), 0.004).x / speed
    }

    #[test]
    fn slow_movement_is_smoothed_fast_movement_is_not_and_between_is_half() {
        let slow = 0.004 / tune::SMOOTH_TIME;
        assert!((at_once(tune::SMOOTH_BELOW) - slow).abs() < 0.001);
        let halfway = f32::midpoint(tune::SMOOTH_BELOW, tune::DIRECT_ABOVE);
        assert!((at_once(halfway) - f32::midpoint(slow, 1.0)).abs() < 0.001);
        assert_eq!(at_once(tune::DIRECT_ABOVE), 1.0);
    }
}
