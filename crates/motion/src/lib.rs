//! Turns gyro and accelerometer readings into steady aiming movement.
//!
//! Aiming works like a mouse: it follows how fast the pad turns and never
//! assumes where the pad points. The approach follows the published notes at
//! gyrowiki.jibbsmart.com; the code is our own.

mod drift;
mod gravity;
mod steady;

use drift::{Drift, HoldStill};
use gravity::Gravity;
use model::tuning::motion as tune;
use model::{MotionSample, Vec2, Vec3};
use steady::Steady;

/// How the "hold still" measurement is going.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HoldStillState {
    /// Nobody asked for one.
    Idle,
    /// Measuring now.
    Measuring,
    /// Finished, and the drift is corrected.
    Done,
    /// The pad moved, so the old correction was kept.
    Moved,
}

/// Follows one controller's motion sensors.
#[derive(Clone, Debug, Default)]
pub struct Motion {
    drift: Drift,
    hold: HoldStill,
    gravity: Gravity,
    steady: Steady,
    last: Option<Clock>,
}

#[derive(Clone, Copy, Debug)]
struct Clock {
    sensor_us: u64,
    pc_us: u64,
}

impl Motion {
    /// Starts with no knowledge of drift.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Takes one reading and returns how far the aim moved, in degrees.
    /// Right and down are positive. `pc_us` is when the PC received it.
    pub fn step(&mut self, sample: &MotionSample, pc_us: u64) -> Vec2 {
        let Some(dt) = self.time_since_last(sample.sensor_time_us, pc_us) else {
            return Vec2::ZERO;
        };
        let raw = sample.gyro;
        if !raw.is_finite() || raw.length() > tune::FASTEST_REAL {
            return Vec2::ZERO;
        }
        let accel = sample.accel.filter(|a| a.is_finite());
        if let Some(measured) = self.hold.watch(raw, dt) {
            self.drift.replace(measured);
        }
        self.drift.watch(raw, accel, dt);
        let gyro = raw - self.drift.value();
        self.gravity.step(gyro, accel, dt);
        self.steady.step(self.gravity.aim(gyro), dt) * dt
    }

    /// Starts measuring drift. The pad should lie still until it finishes.
    pub fn hold_still(&mut self) {
        self.hold.start();
    }

    /// How the measurement is going.
    #[must_use]
    pub fn hold_still_state(&self) -> HoldStillState {
        self.hold.state()
    }

    /// The drift being corrected right now, in degrees per second.
    #[must_use]
    pub fn drift(&self) -> Vec3 {
        self.drift.value()
    }

    /// Seconds since the last reading, or `None` if it should move nothing.
    fn time_since_last(&mut self, sensor_us: u64, pc_us: u64) -> Option<f32> {
        let last = self.last.replace(Clock { sensor_us, pc_us })?;
        // Some copies of the DualShock 4 never advance their own clock.
        let us = match sensor_us.checked_sub(last.sensor_us) {
            Some(0) | None => pc_us.saturating_sub(last.pc_us),
            Some(us) => us,
        };
        let seconds = us as f32 / 1_000_000.0;
        (seconds > 0.0 && seconds <= tune::LONGEST_GAP).then_some(seconds)
    }
}

#[cfg(test)]
mod tests;
