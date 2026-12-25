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
        let calmed = if speed < tune::TREMOR_SPEED {
            rate * (speed / tune::TREMOR_SPEED)
        } else {
            rate
        };
        let direct = ((speed - tune::SMOOTH_BELOW) / (tune::DIRECT_ABOVE - tune::SMOOTH_BELOW))
            .clamp(0.0, 1.0);
        let follow = (dt / tune::SMOOTH_TIME).min(1.0);
        self.slow += (calmed * (1.0 - direct) - self.slow) * follow;
        calmed * direct + self.slow
    }
}
