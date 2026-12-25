//! Every threshold in the app, with its unit and its reason.
//!
//! Nothing outside this file may hold an unexplained number.

/// Turning the gyro into aiming.
pub mod motion {
    /// Degrees per second. Below this speed, movement is scaled down in
    /// proportion, because a resting hand trembles at about 1 to 2.
    pub const TREMOR_SPEED: f32 = 2.5;
    /// Degrees per second. Movement this slow or slower is fully smoothed.
    pub const SMOOTH_BELOW: f32 = 4.0;
    /// Degrees per second. Movement this fast or faster is not smoothed at
    /// all, so quick moves never lag.
    pub const DIRECT_ABOVE: f32 = 12.0;
    /// Seconds. How long smoothing spreads slow movement; under the 50 ms
    /// that people start to notice.
    pub const SMOOTH_TIME: f32 = 0.04;
    /// Seconds. A longer gap between readings moves nothing, so the pointer
    /// never jumps to catch up after a Bluetooth gap.
    pub const LONGEST_GAP: f32 = 0.05;
    /// Degrees per second. Faster than any pad can report; larger is a fault.
    pub const FASTEST_REAL: f32 = 4000.0;

    /// Seconds of stillness looked at in one go.
    pub const STILL_WINDOW: f32 = 0.5;
    /// Readings. Fewer than this in a window say nothing about stillness.
    pub const STILL_MIN_SAMPLES: u32 = 20;
    /// Degrees per second, lowest to highest in a window. Sensor noise on a
    /// table is about 0.3; the steadiest hand is above 2.
    pub const STILL_GYRO_SPREAD: f32 = 1.2;
    /// Units of gravity, lowest to highest in a window. Noise is about 0.01.
    pub const STILL_ACCEL_SPREAD: f32 = 0.035;
    /// Still windows in a row before a small correction is trusted.
    pub const STILL_WINDOWS_SMALL: u32 = 2;
    /// Still windows in a row before a large correction is trusted. Slow,
    /// steady aiming can look still, but not for three seconds.
    pub const STILL_WINDOWS_LARGE: u32 = 6;
    /// Degrees per second. Corrections up to this size count as small.
    pub const SMALL_CORRECTION: f32 = 1.0;
    /// Degrees per second. No working gyro drifts more than this, so a
    /// steadier reading above it means the pad really is turning.
    pub const LARGEST_DRIFT: f32 = 12.0;

    /// Seconds the "hold still" button measures for.
    pub const HOLD_STILL_TIME: f32 = 1.5;
    /// Degrees per second, lowest to highest while holding still. Looser than
    /// the automatic check, because the person said the pad is still.
    pub const HOLD_STILL_SPREAD: f32 = 5.0;

    /// Seconds for the sense of "down" to follow the accelerometer. Slow
    /// enough that shaking the pad does not tilt it.
    pub const GRAVITY_TIME: f32 = 0.6;
    /// Units of gravity. The accelerometer is trusted for "down" only when it
    /// feels close to exactly one gravity.
    pub const GRAVITY_TOLERANCE: f32 = 0.25;
    /// How far turning the pad may lean out of level and still count fully as
    /// turning left or right. 1.41 allows about 45 degrees.
    pub const LEAN_ALLOWANCE: f32 = 1.41;
}

/// Guessing words.
pub mod guess {
    /// Guesses offered: one typed, two more to pick from.
    pub const OFFERED: usize = 3;
    /// How much the language counts against the hand. 1 would trust word
    /// statistics exactly as much as the measured movement.
    pub const LANGUAGE_WEIGHT: f32 = 1.0;
    /// Natural-log cost of a word pair the list has never seen, on top of the
    /// single-word cost. Matches the 15% share used when the list was built.
    pub const UNSEEN_PAIR_COST: f32 = 1.9;

    /// Key widths between points of a swipe once it is evened out.
    pub const SWIPE_SPACING: f32 = 0.25;
    /// Points. Longer swipes are evened out with wider spacing instead.
    pub const SWIPE_MAX_POINTS: usize = 160;
    /// Key widths. How far from a letter's centre a swipe usually turns.
    pub const SWIPE_LETTER_SPREAD: f32 = 0.42;
    /// Key widths. How far a swipe strays from the line between two letters.
    pub const SWIPE_LINE_SPREAD: f32 = 0.45;
    /// Points along the line are not independent, so each counts for this much.
    pub const SWIPE_LINE_WEIGHT: f32 = 0.35;
    /// Key widths. Words starting or ending further away than this from the
    /// swipe's ends are not considered.
    pub const SWIPE_END_REACH: f32 = 1.7;
    /// Key widths. The same limit when the thumb could not see the keys.
    pub const SWIPE_END_REACH_BLIND: f32 = 2.6;
    /// Key widths. How far off a whole swipe may sit when made blind, on a
    /// touchpad. A sharp shape in the wrong place can then still win.
    pub const BLIND_OFFSET_SPREAD: f32 = 0.8;
    /// Words that get the slower second look for blind swipes.
    pub const BLIND_SHORTLIST: usize = 150;
    /// How strongly a swipe much longer or shorter than the word counts
    /// against it, as a spread of the natural log of the two lengths.
    pub const SWIPE_LENGTH_SPREAD: f32 = 0.25;

    /// Key widths. How far from the wanted key a press usually lands.
    pub const PRESS_SPREAD: f32 = 0.5;
    /// Key widths. A press this close to the centre always types that key.
    pub const PRESS_CERTAIN: f32 = 0.33;
    /// Cost for each letter a finished word still needs, so near-complete
    /// words come first.
    pub const MISSING_LETTER_COST: f32 = 0.35;
    /// Smallest share of belief any letter keeps, so an unusual word can
    /// always be typed.
    pub const LETTER_FLOOR: f32 = 0.02;
}
