//! Made-up flicks on made-up screens.

use super::*;
use model::{Area, TargetKind};

const SCREEN: Area = Area::new(0.0, 0.0, 1920.0, 1080.0);
const STEP_US: u64 = 4_000;

fn button(x: f32, y: f32) -> Target {
    Target::new(Area::new(x - 40.0, y - 15.0, x + 40.0, y + 15.0), TargetKind::Click)
}

/// A toolbar with a button every 100 pixels, from 100 to 1800.
fn toolbar() -> Vec<Target> {
    (1..=18).map(|i| button(i as f32 * 100.0, 500.0)).collect()
}

/// A stick, a pointer and a screen.
struct Rig {
    lock: LockOn,
    pointer: Vec2,
    targets: Vec<Target>,
    time_us: u64,
    landed: u32,
    jumps: bool,
    wishes: Preferences,
    habits: Habits,
    swipes: Vec<bool>,
}

impl Rig {
    fn new(pointer: Vec2, targets: Vec<Target>) -> Self {
        Self {
            lock: LockOn::default(),
            pointer,
            targets,
            time_us: 1_000_000,
            landed: 0,
            jumps: true,
            wishes: Preferences::default(),
            habits: Habits::default(),
            swipes: Vec::new(),
        }
    }

    fn feed(&mut self, stick: Vec2) {
        self.feed_every(stick, STEP_US);
    }

    fn feed_every(&mut self, stick: Vec2, every_us: u64) {
        self.time_us += every_us;
        let desk = Desk { pointer: self.pointer, screen: SCREEN, targets: &self.targets, program: 0 };
        match self.lock.step(
            stick,
            self.time_us,
            every_us as f32 / 1_000_000.0,
            &desk,
            &self.wishes,
            &mut self.habits,
            1.0,
            self.jumps,
        ) {
            Some(Steer::Swipe(up, _)) => self.swipes.push(up),
            Some(Steer::To(at)) => self.pointer = at,
            Some(Steer::Landed(at)) => {
                self.pointer = at;
                self.landed += 1;
            }
            Some(Steer::By(by)) => self.pointer += by,
            None => {}
        }
    }

    /// Pushes the stick all the way in `rise_ms`, holds it, and lets go.
    fn push(&mut self, toward: Vec2, rise_ms: u64, hold_ms: u64) -> &mut Self {
        let steps = (rise_ms * 1_000 / STEP_US).max(1);
        for i in 1..=steps {
            self.feed(toward * (i as f32 / steps as f32));
        }
        for _ in 0..hold_ms * 1_000 / STEP_US {
            self.feed(toward);
        }
        for _ in 0..40 {
            self.feed(Vec2::ZERO);
        }
        self
    }
}

const RIGHT: Vec2 = Vec2::new(1.0, 0.0);
const LEFT: Vec2 = Vec2::new(-1.0, 0.0);
const DOWN: Vec2 = Vec2::new(0.0, 1.0);

#[test]
fn a_slow_push_goes_to_the_nearest_target() {
    let mut rig = Rig::new(Vec2::new(300.0, 500.0), toolbar());
    rig.push(RIGHT, 180, 20);
    assert_eq!(rig.pointer, Vec2::new(400.0, 500.0));
    assert_eq!(rig.landed, 1);
}

#[test]
fn the_faster_the_push_the_further_the_target() {
    let reached: Vec<f32> = [180, 100, 60, 40, 24, 12]
        .into_iter()
        .map(|rise_ms| {
            let mut rig = Rig::new(Vec2::new(100.0, 500.0), toolbar());
            rig.push(RIGHT, rise_ms, 20);
            rig.pointer.x
        })
        .collect();
    println!("pushes of 180, 100, 60, 40, 24 and 12 ms reach {reached:?}");
    assert!(reached.is_sorted(), "{reached:?}");
    assert_eq!(reached[0], 200.0, "the slowest takes the next one");
    assert!(reached[5] >= 1300.0, "the fastest crosses most of the screen: {reached:?}");
    let mut different = reached.clone();
    different.dedup();
    assert!(different.len() >= 4, "speeds can be told apart: {reached:?}");
}

#[test]
fn a_flick_with_nothing_that_far_takes_the_furthest_there_is() {
    let mut rig = Rig::new(Vec2::new(100.0, 500.0), vec![button(300.0, 500.0), button(500.0, 500.0)]);
    rig.push(RIGHT, 12, 20);
    assert_eq!(rig.pointer.x, 500.0);
}

#[test]
fn it_goes_where_the_stick_points_and_never_behind() {
    let around = vec![button(500.0, 300.0), button(500.0, 700.0), button(300.0, 500.0), button(700.0, 500.0)];
    for (toward, wanted) in [
        (RIGHT, (700.0, 500.0)),
        (LEFT, (300.0, 500.0)),
        (DOWN, (500.0, 700.0)),
        (DOWN * -1.0, (500.0, 300.0)),
    ] {
        let mut rig = Rig::new(Vec2::new(500.0, 500.0), around.clone());
        rig.push(toward, 120, 20);
        assert_eq!(rig.pointer, Vec2::new(wanted.0, wanted.1));
    }
    let mut rig = Rig::new(Vec2::new(500.0, 500.0), vec![button(300.0, 500.0)]);
    rig.push(RIGHT, 120, 20);
    assert_eq!(rig.pointer, Vec2::new(500.0, 500.0), "nothing that way, so it stays");
}

#[test]
fn a_target_in_line_beats_a_nearer_one_off_to_the_side() {
    let mut rig = Rig::new(Vec2::new(100.0, 500.0), vec![button(260.0, 400.0), button(330.0, 505.0)]);
    rig.push(RIGHT, 180, 20);
    assert_eq!(rig.pointer, Vec2::new(330.0, 505.0));
}

#[test]
fn holding_on_after_the_jump_moves_freely() {
    let mut rig = Rig::new(Vec2::new(100.0, 500.0), vec![button(200.0, 500.0)]);
    rig.push(RIGHT, 180, 1_100);
    assert!(rig.pointer.x > 700.0, "{:?}", rig.pointer);
}

#[test]
fn letting_go_of_free_movement_near_a_button_settles_on_it() {
    let targets = vec![button(200.0, 500.0), button(900.0, 500.0)];
    let mut rig = Rig::new(Vec2::new(100.0, 500.0), targets);
    rig.push(RIGHT, 180, 240);
    // Glide freely until just short of the second button.
    while rig.pointer.x < 840.0 {
        rig.feed(RIGHT);
    }
    for _ in 0..40 {
        rig.feed(Vec2::ZERO);
    }
    assert_eq!(rig.pointer, Vec2::new(900.0, 500.0));
}

#[test]
fn without_targets_or_with_jumps_off_the_stick_just_moves_the_pointer() {
    for (targets, jumps) in [(vec![], true), (toolbar(), false)] {
        let mut rig = Rig::new(Vec2::new(350.0, 520.0), targets);
        rig.jumps = jumps;
        rig.push(RIGHT, 40, 500);
        assert_eq!(rig.landed, 0);
        assert!((700.0..1400.0).contains(&rig.pointer.x), "{:?}", rig.pointer);
        assert_eq!(rig.pointer.y, 520.0);
    }
}

#[test]
fn a_second_flick_during_a_glide_goes_on_from_the_target() {
    let mut rig = Rig::new(Vec2::new(100.0, 500.0), toolbar());
    for _ in 0..2 {
        for i in 1..=45 {
            rig.feed(RIGHT * (i as f32 / 45.0));
        }
        rig.feed(Vec2::ZERO);
    }
    for _ in 0..40 {
        rig.feed(Vec2::ZERO);
    }
    assert_eq!(rig.pointer.x, 300.0);
}

#[test]
fn a_long_list_line_is_entered_straight_below_the_pointer() {
    let line = Target::new(Area::new(100.0, 600.0, 1100.0, 630.0), TargetKind::Click);
    let mut rig = Rig::new(Vec2::new(300.0, 500.0), vec![line]);
    rig.push(DOWN, 180, 20);
    assert_eq!(rig.pointer, Vec2::new(300.0, 615.0));
}

#[test]
fn a_worn_stick_that_never_quite_rests_does_not_jump() {
    let mut rig = Rig::new(Vec2::new(300.0, 500.0), toolbar());
    for i in 0..500 {
        rig.feed(Vec2::new(0.1 + 0.02 * (i as f32).sin(), 0.03));
    }
    assert_eq!(rig.pointer, Vec2::new(300.0, 500.0));
}

#[test]
fn broken_stick_values_do_nothing() {
    let mut rig = Rig::new(Vec2::new(300.0, 500.0), toolbar());
    rig.feed(Vec2::new(f32::NAN, 1.0));
    rig.feed(Vec2::new(f32::INFINITY, 0.0));
    assert_eq!(rig.pointer, Vec2::new(300.0, 500.0));
}

/// How far a real stick moves in a short, light flick: it never reaches the
/// rim and is back before a slow push would have been judged.
#[test]
fn a_short_light_flick_counts() {
    let mut rig = Rig::new(Vec2::new(300.0, 500.0), toolbar());
    for tilt in [0.0, 0.2, 0.4, 0.6, 0.65, 0.5, 0.3, 0.1, 0.0] {
        rig.feed(RIGHT * tilt);
    }
    for _ in 0..40 {
        rig.feed(Vec2::ZERO);
    }
    assert!(rig.pointer.x > 300.0, "nothing happened");
    assert_eq!(rig.landed, 1);
}

/// A released stick swings a little past the middle.
#[test]
fn a_stick_swinging_back_past_the_middle_does_not_jump_back() {
    let mut rig = Rig::new(Vec2::new(300.0, 500.0), toolbar());
    rig.push(RIGHT, 180, 20);
    let there = rig.pointer;
    for tilt in [-0.12, -0.25, -0.33, -0.28, -0.16, -0.05, 0.0] {
        rig.feed(RIGHT * tilt);
    }
    for _ in 0..40 {
        rig.feed(Vec2::ZERO);
    }
    assert_eq!(rig.pointer, there);
}

/// Bluetooth and cables bring between 125 and 1000 readings a second.
#[test]
fn a_push_means_the_same_however_often_the_controller_reports() {
    for rise_ms in [24_u64, 60, 120] {
        let reached: Vec<f32> = [1_000, 1_250, 4_000, 8_000]
            .into_iter()
            .map(|every_us: u64| {
                let targets: Vec<Target> = (1..=36).map(|i| button(i as f32 * 50.0, 500.0)).collect();
                let mut rig = Rig::new(Vec2::new(50.0, 500.0), targets);
                let mut at_us = 0;
                while at_us < rise_ms * 1_000 + 300_000 {
                    at_us += every_us;
                    let share = (at_us as f32 / (rise_ms * 1_000) as f32).min(1.0);
                    let stick = if at_us > rise_ms * 1_000 + 30_000 { Vec2::ZERO } else { RIGHT * share };
                    rig.feed_every(stick, every_us);
                }
                rig.pointer.x
            })
            .collect();
        println!("{rise_ms} ms: {reached:?}");
        let (least, most) = reached.iter().fold((f32::MAX, 0.0_f32), |(a, b), x| (a.min(*x), b.max(*x)));
        assert!(most / least < 1.5, "{rise_ms} ms: {reached:?}");
    }
}

#[test]
fn a_small_push_moves_slowly_and_never_off_the_button() {
    let mut rig = Rig::new(Vec2::new(300.0, 500.0), toolbar());
    for i in 0..500 {
        rig.feed(RIGHT * (i as f32 / 100.0).min(0.5));
    }
    assert!((339.0..=341.0).contains(&rig.pointer.x), "at the edge, not over it: {:?}", rig.pointer);
    (0..20).for_each(|_| rig.feed(Vec2::ZERO));
    assert!((339.0..=341.0).contains(&rig.pointer.x), "letting go changes nothing");
    rig.push(RIGHT, 100, 20);
    assert!(rig.pointer.x >= 400.0, "a clear push leaves");
}

#[test]
fn less_stickiness_lets_go_sooner() {
    let leaves = |stickiness: f32| {
        (20..=100).step_by(2).find(|percent| {
            let mut rig = Rig::new(Vec2::new(300.0, 500.0), toolbar());
            rig.wishes.stickiness = stickiness;
            for i in 0..100 {
                rig.feed(RIGHT * (*percent as f32 / 100.0) * (i as f32 / 25.0).min(1.0));
            }
            (0..40).for_each(|_| rig.feed(Vec2::ZERO));
            !rig.targets[2].area.contains(rig.pointer)
        })
    };
    let [loose, usual, firm] = [0.0, 0.6, 1.0].map(|s| leaves(s).unwrap());
    println!("a push leaves the button from {loose}, {usual} and {firm} percent");
    assert!(loose < usual && usual < firm && firm <= 90);
}

#[test]
fn pushing_harder_while_holding_goes_further() {
    let mut rig = Rig::new(Vec2::new(100.0, 500.0), toolbar());
    (1..=45).for_each(|i| rig.feed(RIGHT * (i as f32 / 45.0 * 0.7)));
    (0..40).for_each(|_| rig.feed(RIGHT * 0.7));
    let near = rig.pointer.x;
    (0..40).for_each(|_| rig.feed(RIGHT * 0.85));
    assert!(rig.pointer.x > near, "{near} and then {}", rig.pointer.x);
}

#[test]
fn going_on_without_a_click_does_not_come_back_to_the_same_thing() {
    let pair = vec![button(300.0, 500.0), button(420.0, 500.0)];
    let mut rig = Rig::new(Vec2::new(300.0, 500.0), pair);
    rig.push(RIGHT, 100, 10);
    assert_eq!(rig.pointer.x, 420.0);
    rig.push(LEFT, 100, 10);
    assert_eq!(rig.pointer.x, 300.0, "but there is always somewhere to go");
}

#[test]
fn what_it_learned_decides_between_two_equally_good_ones() {
    let up_and_down = vec![button(600.0, 440.0), button(600.0, 560.0)];
    for (often, wanted) in [(0, 440.0), (1, 560.0)] {
        let mut rig = Rig::new(Vec2::new(300.0, 500.0), up_and_down.clone());
        (0..5).for_each(|_| rig.habits.clicked(0, up_and_down[often].mark));
        rig.push(RIGHT, 60, 20);
        assert_eq!(rig.pointer.y, wanted);
    }
}
