use model::tuning::motion as tune;
use model::{Vec2, Vec3};

/// Which way is up, seen from the pad.
#[derive(Clone, Debug, Default)]
pub(crate) struct Gravity {
    up: Option<Vec3>,
}

impl Gravity {
    /// Follows the pad as it turns, corrected slowly by the accelerometer.
    pub(crate) fn step(&mut self, gyro: Vec3, accel: Option<Vec3>, dt: f32) {
        let turned = self.up.and_then(|up| {
            // The pad turned one way, so "up" turned the other way inside it.
            let radians = gyro * (dt.to_radians());
            (up - radians.cross(up)).unit()
        });
        let felt = accel.filter(|a| (a.length() - 1.0).abs() <= tune::GRAVITY_TOLERANCE).and_then(Vec3::unit);
        self.up = match (turned, felt) {
            (Some(up), Some(felt)) => {
                let pull = (dt / tune::GRAVITY_TIME).min(1.0);
                (up + (felt - up) * pull).unit()
            }
            (Some(up), None) => Some(up),
            (None, felt) => felt,
        };
    }

    /// Turning rate as aiming: right and down are positive.
    ///
    /// Turning left or right is measured around true vertical, so it works the
    /// same with the pad flat, tilted up in the lap or leaning to one side.
    pub(crate) fn aim(&self, gyro: Vec3) -> Vec2 {
        let up = self.up.unwrap_or(Vec3::new(0.0, 1.0, 0.0));
        let around_vertical = gyro.y * up.y + gyro.z * up.z;
        let most = gyro.y.hypot(gyro.z);
        let turn = (around_vertical.abs() * tune::LEAN_ALLOWANCE).min(most);
        Vec2::new(-turn.copysign(around_vertical), -gyro.x)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const UP: Vec3 = Vec3::new(0.0, 1.0, 0.0);

    fn settle(seconds: f32, felt: Vec3) -> Vec3 {
        let mut gravity = Gravity::default();
        gravity.step(Vec3::ZERO, Some(UP), 0.004);
        for _ in 0..(seconds / 0.004) as u32 {
            gravity.step(Vec3::ZERO, Some(felt), 0.004);
        }
        gravity.up.unwrap()
    }

    #[test]
    fn a_new_down_is_believed_slowly_and_then_fully() {
        let tilted = Vec3::new(0.6, 0.8, 0.0);
        let after = |seconds| (settle(seconds, tilted) - tilted).length();
        assert!(after(0.0) > 0.6);
        // One time constant leaves about a third of the way to go.
        assert!((0.15..0.3).contains(&after(tune::GRAVITY_TIME)), "{}", after(tune::GRAVITY_TIME));
        assert!(after(5.0) < 0.01);
    }

    #[test]
    fn a_shake_does_not_count_as_down() {
        assert_eq!(settle(1.0, Vec3::new(2.0, 1.0, 0.0)), UP);
    }

    #[test]
    fn leaning_a_little_still_counts_as_a_full_turn() {
        let mut gravity = Gravity::default();
        gravity.step(Vec3::ZERO, Some(Vec3::new(0.0, 0.8, -0.6)), 0.004);
        // Turned exactly around the pad's own up, 37 degrees off vertical.
        assert_eq!(gravity.aim(Vec3::new(0.0, -50.0, 0.0)).x, 50.0);
        // Rolling a flat pad is no turn at all.
        let mut flat = Gravity::default();
        flat.step(Vec3::ZERO, Some(UP), 0.004);
        assert_eq!(flat.aim(Vec3::new(0.0, 0.0, 50.0)).x.abs(), 0.0);
    }
}
