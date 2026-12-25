use model::{Button, MotionSample, PadId, PadRecord, Touch, Vec2, Vec3};

/// Writes controller readings step by step, as a real pad would send them.
#[derive(Clone, Debug)]
pub struct PadScript {
    now: PadRecord,
    turning: Vec3,
    readings: Vec<PadRecord>,
}

impl Default for PadScript {
    fn default() -> Self {
        Self::new()
    }
}

impl PadScript {
    /// Time between readings of a DualShock 4 over Bluetooth, about.
    pub const STEP_US: u64 = 4_000;

    /// A pad held flat and still, with nothing pressed.
    #[must_use]
    pub fn new() -> Self {
        Self { now: PadRecord::at_rest(PadId(1), 1_000_000), turning: Vec3::ZERO, readings: Vec::new() }
    }

    /// Everything written so far.
    #[must_use]
    pub fn readings(&self) -> &[PadRecord] {
        &self.readings
    }

    /// Hands over what was written and carries on from the same moment.
    pub fn take(&mut self) -> Vec<PadRecord> {
        std::mem::take(&mut self.readings)
    }

    /// Lets time pass with everything held as it is.
    pub fn wait_ms(&mut self, ms: u64) -> &mut Self {
        for _ in 0..(ms * 1_000 / Self::STEP_US).max(1) {
            self.tick();
        }
        self
    }

    /// Presses a button down.
    pub fn down(&mut self, button: Button) -> &mut Self {
        self.now.buttons.set(button, true);
        self.wait_ms(20)
    }

    /// Lets a button go.
    pub fn up(&mut self, button: Button) -> &mut Self {
        self.now.buttons.set(button, false);
        self.wait_ms(20)
    }

    /// Presses a button and lets it go.
    pub fn tap(&mut self, button: Button) -> &mut Self {
        self.down(button).wait_ms(40).up(button)
    }

    /// Pulls the right trigger the way a finger does, over about 60 ms.
    pub fn pull_right(&mut self) -> &mut Self {
        for step in 1..=15 {
            self.now.right_trigger = step as f32 / 15.0;
            self.tick();
        }
        self
    }

    /// Lets the right trigger spring back.
    pub fn release_right(&mut self) -> &mut Self {
        for step in (0..10).rev() {
            self.now.right_trigger = step as f32 / 10.0;
            self.tick();
        }
        self
    }

    /// Pulls the left trigger all the way.
    pub fn pull_left(&mut self) -> &mut Self {
        for step in 1..=15 {
            self.now.left_trigger = step as f32 / 15.0;
            self.tick();
        }
        self
    }

    /// Lets the left trigger spring back.
    pub fn release_left(&mut self) -> &mut Self {
        for step in (0..10).rev() {
            self.now.left_trigger = step as f32 / 10.0;
            self.tick();
        }
        self
    }

    /// Puts the sticks somewhere and leaves them there.
    pub fn sticks(&mut self, left: Vec2, right: Vec2) -> &mut Self {
        self.now.left_stick = left;
        self.now.right_stick = right;
        self.wait_ms(30)
    }

    /// Turns the pad so the aim moves by these many degrees, over `ms`.
    pub fn aim_by(&mut self, degrees: Vec2, ms: u64) -> &mut Self {
        let seconds = ms as f32 / 1_000.0;
        self.turning = Vec3::new(-degrees.y / seconds, -degrees.x / seconds, 0.0);
        self.wait_ms(ms);
        self.turning = Vec3::ZERO;
        self
    }

    /// Turns the pad so the aim follows a path, given in degrees per point.
    pub fn aim_along(&mut self, path: &[Vec2]) -> &mut Self {
        for pair in path.windows(2) {
            if let [a, b] = pair {
                let rate = (*b - *a) * (1_000_000.0 / Self::STEP_US as f32);
                self.turning = Vec3::new(-rate.y, -rate.x, 0.0);
                self.tick();
            }
        }
        self.turning = Vec3::ZERO;
        self
    }

    /// Puts one finger on the touchpad, or lifts it.
    pub fn finger(&mut self, at: Option<Vec2>) -> &mut Self {
        self.fingers(at, None)
    }

    /// Puts up to two fingers on the touchpad.
    pub fn fingers(&mut self, first: Option<Vec2>, second: Option<Vec2>) -> &mut Self {
        self.now.touches = [first, second].map(|finger| finger.map(|at| Touch { at }));
        self.tick();
        self
    }

    fn tick(&mut self) {
        self.now.time_us += Self::STEP_US;
        self.now.motion = Some(MotionSample {
            gyro: self.turning,
            accel: Some(Vec3::new(0.0, 1.0, 0.0)),
            sensor_time_us: self.now.time_us,
        });
        self.readings.push(self.now);
    }
}
