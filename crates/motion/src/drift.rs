use crate::HoldStillState;
use model::Vec3;
use model::tuning::motion as tune;

/// Lowest, highest and average of a run of readings.
#[derive(Clone, Copy, Debug, Default)]
struct Spread {
    count: u32,
    seconds: f32,
    low: Vec3,
    high: Vec3,
    sum: Vec3,
}

impl Spread {
    fn add(&mut self, value: Vec3, dt: f32) {
        if self.count == 0 {
            (self.low, self.high) = (value, value);
        }
        self.low = self.low.min(value);
        self.high = self.high.max(value);
        self.sum = self.sum + value;
        self.count += 1;
        self.seconds += dt;
    }

    fn width(&self) -> f32 {
        (self.high - self.low).largest_part()
    }

    fn mean(&self) -> Vec3 {
        if self.count == 0 { Vec3::ZERO } else { self.sum * (1.0 / self.count as f32) }
    }
}

/// Learns what a still gyro wrongly reports, whenever the pad lies still.
#[derive(Clone, Debug, Default)]
pub(crate) struct Drift {
    value: Vec3,
    gyro: Spread,
    accel: Spread,
    still_windows: u32,
}

impl Drift {
    pub(crate) fn value(&self) -> Vec3 {
        self.value
    }

    pub(crate) fn replace(&mut self, value: Vec3) {
        *self = Self { value, ..Self::default() };
    }

    pub(crate) fn watch(&mut self, gyro: Vec3, accel: Option<Vec3>, dt: f32) {
        self.gyro.add(gyro, dt);
        // Without an accelerometer the gyro alone has to decide.
        self.accel.add(accel.unwrap_or_default(), dt);
        if self.gyro.seconds < tune::STILL_WINDOW {
            return;
        }
        let gyro = std::mem::take(&mut self.gyro);
        let accel = std::mem::take(&mut self.accel);
        let measured = gyro.mean();
        let still = gyro.count >= tune::STILL_MIN_SAMPLES
            && gyro.width() <= tune::STILL_GYRO_SPREAD
            && accel.width() <= tune::STILL_ACCEL_SPREAD
            && measured.length() <= tune::LARGEST_DRIFT;
        if !still {
            self.still_windows = 0;
            return;
        }
        self.still_windows += 1;
        let change = (measured - self.value).length();
        let needed = if change <= tune::SMALL_CORRECTION {
            tune::STILL_WINDOWS_SMALL
        } else {
            tune::STILL_WINDOWS_LARGE
        };
        if self.still_windows >= needed {
            self.value = measured;
        }
    }
}

/// The measurement a person starts by hand.
#[derive(Clone, Debug, Default)]
pub(crate) struct HoldStill {
    running: Option<Spread>,
    result: Option<HoldStillState>,
}

impl HoldStill {
    pub(crate) fn start(&mut self) {
        self.running = Some(Spread::default());
        self.result = None;
    }

    pub(crate) fn state(&self) -> HoldStillState {
        match (&self.running, self.result) {
            (Some(_), _) => HoldStillState::Measuring,
            (None, Some(done)) => done,
            (None, None) => HoldStillState::Idle,
        }
    }

    /// Returns the measured drift once, when the measurement succeeds.
    pub(crate) fn watch(&mut self, gyro: Vec3, dt: f32) -> Option<Vec3> {
        let spread = self.running.as_mut()?;
        spread.add(gyro, dt);
        if spread.seconds < tune::HOLD_STILL_TIME {
            return None;
        }
        let (mean, width) = (spread.mean(), spread.width());
        self.running = None;
        if width <= tune::HOLD_STILL_SPREAD && mean.length() <= tune::LARGEST_DRIFT {
            self.result = Some(HoldStillState::Done);
            Some(mean)
        } else {
            self.result = Some(HoldStillState::Moved);
            None
        }
    }
}
