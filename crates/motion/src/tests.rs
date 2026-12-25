//! Known recordings with known answers: a still pad, a slow turn, a fast
//! flick, a shaky hand, a drifting gyro and gaps in the signal.

use super::*;

const STEP_US: u64 = 4_000;
const FLAT: Vec3 = Vec3::new(0.0, 1.0, 0.0);

struct Rig {
    motion: Motion,
    time_us: u64,
    seed: u32,
}

impl Rig {
    fn new() -> Self {
        let mut rig = Self { motion: Motion::new(), time_us: 1_000_000, seed: 7 };
        // The first reading only starts the clock; the second one counts.
        rig.feed(Vec3::ZERO, FLAT);
        rig.feed(Vec3::ZERO, FLAT);
        rig
    }

    fn feed(&mut self, gyro: Vec3, accel: Vec3) -> Vec2 {
        self.time_us += STEP_US;
        let sample = MotionSample { gyro, accel: Some(accel), sensor_time_us: self.time_us };
        self.motion.step(&sample, self.time_us)
    }

    fn noise(&mut self, size: f32) -> f32 {
        self.seed = self.seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        ((self.seed >> 16) as f32 / 32_768.0 - 1.0) * size
    }

    /// Holds a turning rate, with table-like sensor noise on top.
    fn hold(&mut self, gyro: Vec3, accel: Vec3, seconds: f32) -> Vec2 {
        let mut total = Vec2::ZERO;
        for _ in 0..(seconds * 250.0) as u32 {
            let noisy = gyro + Vec3::new(self.noise(0.15), self.noise(0.15), self.noise(0.15));
            total += self.feed(noisy, accel);
        }
        total
    }
}

fn close(a: f32, b: f32, within: f32) -> bool {
    (a - b).abs() <= within
}

#[test]
fn turning_the_pad_right_moves_the_aim_right_by_the_same_angle() {
    let mut rig = Rig::new();
    let moved = rig.hold(Vec3::new(0.0, -40.0, 0.0), FLAT, 0.5);
    assert!(close(moved.x, 20.0, 0.3), "{moved:?}");
    assert!(close(moved.y, 0.0, 0.3), "{moved:?}");
}

#[test]
fn tipping_the_front_up_moves_the_aim_up() {
    let mut rig = Rig::new();
    let moved = rig.hold(Vec3::new(40.0, 0.0, 0.0), FLAT, 0.25);
    assert!(close(moved.y, -10.0, 0.3), "{moved:?}");
}

#[test]
fn turning_works_the_same_with_the_pad_held_upright() {
    // Front pointing at the ceiling: "up" now runs from the player's side to
    // the far side of the pad, so turning in the chair is a roll to the pad.
    let upright = Vec3::new(0.0, 0.0, -1.0);
    let mut rig = Rig::new();
    rig.hold(Vec3::ZERO, upright, 4.0);
    let moved = rig.hold(Vec3::new(0.0, 0.0, 40.0), upright, 0.5);
    assert!(close(moved.x, 20.0, 0.5), "{moved:?}");
}

#[test]
fn a_shaky_hand_barely_moves_the_aim() {
    let mut rig = Rig::new();
    let mut widest = 0.0_f32;
    let mut at = Vec2::ZERO;
    for i in 0..500 {
        // Hands tremble at about 9 times a second.
        let wave = (i as f32 * 0.004 * 9.0 * std::f32::consts::TAU).sin() * 1.5;
        at += rig.feed(Vec3::new(wave, wave, 0.0), FLAT);
        widest = widest.max(at.length());
    }
    // Without damping the same tremble swings 0.075 degrees.
    assert!(widest < 0.04, "wandered {widest} degrees");
}

#[test]
fn a_fast_flick_is_not_delayed() {
    let mut rig = Rig::new();
    let first = rig.feed(Vec3::new(0.0, -200.0, 0.0), FLAT);
    assert!(close(first.x, 0.8, 0.01), "{first:?}");
}

#[test]
fn a_pad_left_on_a_table_learns_its_own_drift() {
    let mut rig = Rig::new();
    let drift = Vec3::new(0.6, -0.4, 0.2);
    rig.hold(drift, FLAT, 1.5);
    let moved = rig.hold(drift, FLAT, 10.0);
    assert!((rig.motion.drift() - drift).length() < 0.05, "{:?}", rig.motion.drift());
    assert!(moved.length() < 0.05, "crept {moved:?}");
}

#[test]
fn a_large_drift_is_corrected_only_after_three_still_seconds() {
    let mut rig = Rig::new();
    let drift = Vec3::new(0.0, 5.0, 0.0);
    rig.hold(drift, FLAT, 2.0);
    assert_eq!(rig.motion.drift(), Vec3::ZERO);
    rig.hold(drift, FLAT, 1.6);
    assert!((rig.motion.drift() - drift).length() < 0.1, "{:?}", rig.motion.drift());
}

#[test]
fn slow_aiming_by_hand_is_not_mistaken_for_drift() {
    let mut rig = Rig::new();
    let mut moved = 0.0;
    for i in 0..1500 {
        let wobble = (i as f32 * 0.23).sin() * 1.4;
        moved += rig.feed(Vec3::new(0.3, -6.0 + wobble, 0.0), FLAT).x;
    }
    assert_eq!(rig.motion.drift(), Vec3::ZERO);
    assert!(close(moved, 36.0, 1.5), "{moved}");
}

#[test]
fn a_gap_in_the_signal_never_makes_the_aim_jump() {
    let mut rig = Rig::new();
    rig.time_us += 400_000;
    let moved = rig.feed(Vec3::new(0.0, -300.0, 0.0), FLAT);
    assert_eq!(moved, Vec2::ZERO);
}

#[test]
fn a_pad_whose_own_clock_is_stuck_still_works() {
    let mut motion = Motion::new();
    let sample = MotionSample { gyro: Vec3::new(0.0, -100.0, 0.0), accel: Some(FLAT), sensor_time_us: 5 };
    motion.step(&sample, 0);
    let moved = motion.step(&sample, 4_000);
    assert!(close(moved.x, 0.4, 0.01), "{moved:?}");
}

#[test]
fn broken_readings_move_nothing() {
    let mut rig = Rig::new();
    assert_eq!(rig.feed(Vec3::new(f32::NAN, 1.0, 1.0), FLAT), Vec2::ZERO);
    assert_eq!(rig.feed(Vec3::new(9_000.0, 0.0, 0.0), FLAT), Vec2::ZERO);
    let after = rig.feed(Vec3::new(0.0, -100.0, 0.0), FLAT);
    assert!(close(after.x, 0.4, 0.01), "{after:?}");
}

#[test]
fn hold_still_corrects_drift_at_once() {
    let mut rig = Rig::new();
    assert_eq!(rig.motion.hold_still_state(), HoldStillState::Idle);
    rig.motion.hold_still();
    rig.hold(Vec3::new(0.0, 3.0, 0.0), FLAT, 1.0);
    assert_eq!(rig.motion.hold_still_state(), HoldStillState::Measuring);
    rig.hold(Vec3::new(0.0, 3.0, 0.0), FLAT, 0.6);
    assert_eq!(rig.motion.hold_still_state(), HoldStillState::Done);
    assert!(close(rig.motion.drift().y, 3.0, 0.05));
}

#[test]
fn hold_still_says_so_when_the_pad_moved() {
    let mut rig = Rig::new();
    rig.motion.hold_still();
    rig.hold(Vec3::ZERO, FLAT, 0.5);
    rig.hold(Vec3::new(0.0, 30.0, 0.0), FLAT, 1.1);
    assert_eq!(rig.motion.hold_still_state(), HoldStillState::Moved);
    assert_eq!(rig.motion.drift(), Vec3::ZERO);
}

#[test]
fn the_sense_of_up_follows_the_gyro_when_the_accelerometer_is_missing() {
    let mut rig = Rig::new();
    let blind = |rig: &mut Rig, gyro: Vec3| {
        rig.time_us += STEP_US;
        let sample = MotionSample { gyro, accel: None, sensor_time_us: rig.time_us };
        rig.motion.step(&sample, rig.time_us)
    };
    // Tip the front up by a quarter turn in one second.
    for _ in 0..250 {
        blind(&mut rig, Vec3::new(90.0, 0.0, 0.0));
    }
    // Turning right in the chair is now a roll, seen from the pad.
    let mut turned = Vec2::ZERO;
    for _ in 0..125 {
        turned += blind(&mut rig, Vec3::new(0.0, 0.0, 40.0));
    }
    assert!(close(turned.x, 20.0, 0.5), "{turned:?}");
}

#[test]
fn a_tilted_start_is_levelled_by_the_accelerometer_within_seconds() {
    let mut rig = Rig::new();
    let upright = Vec3::new(0.0, 0.0, -1.0);
    rig.hold(Vec3::ZERO, upright, 0.6);
    // After one time constant it is most of the way, not yet all of it.
    let early = rig.hold(Vec3::new(0.0, 40.0, 0.0), upright, 0.1).x;
    rig.hold(Vec3::ZERO, upright, 5.0);
    let late = rig.hold(Vec3::new(0.0, 40.0, 0.0), upright, 0.1).x;
    assert!(early.abs() > late.abs() + 0.5, "{early} then {late}");
}

#[test]
fn middling_speeds_keep_their_full_distance() {
    for speed in [5.0, 8.0, 11.0] {
        let mut rig = Rig::new();
        let mut moved = 0.0;
        for _ in 0..250 {
            moved += rig.feed(Vec3::new(0.0, -speed, 0.0), FLAT).x;
        }
        assert!(close(moved, speed, 0.35), "{moved} of {speed}");
    }
}

#[test]
fn drift_that_changes_a_little_is_followed_within_a_second() {
    let mut rig = Rig::new();
    rig.hold(Vec3::new(0.0, 5.0, 0.0), FLAT, 4.0);
    rig.hold(Vec3::new(0.0, 5.7, 0.0), FLAT, 1.6);
    assert!(close(rig.motion.drift().y, 5.7, 0.1), "{:?}", rig.motion.drift());
}

#[test]
fn a_smooth_steady_turn_is_not_accepted_as_lying_still() {
    let mut rig = Rig::new();
    rig.motion.hold_still();
    rig.hold(Vec3::new(0.0, 20.0, 0.0), FLAT, 1.6);
    assert_eq!(rig.motion.hold_still_state(), HoldStillState::Moved);
}
