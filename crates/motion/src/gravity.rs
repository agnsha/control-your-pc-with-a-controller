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
        let felt = accel
            .filter(|a| (a.length() - 1.0).abs() <= tune::GRAVITY_TOLERANCE)
            .and_then(Vec3::unit);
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
