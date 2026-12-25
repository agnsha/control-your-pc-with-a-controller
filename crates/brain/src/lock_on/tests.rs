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
        let desk = Desk { pointer: self.pointer, screen: SCREEN, targets: &self.targets, program: 1 };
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

    /// Pushes the stick out in `rise_ms`, holds it, and lets go.
    fn push(&mut self, stick: Vec2, rise_ms: u64, hold_ms: u64) -> &mut Self {
        let steps = (rise_ms * 1_000 / STEP_US).max(1);
        (1..=steps).for_each(|i| self.feed(stick * (i as f32 / steps as f32)));
        (0..hold_ms * 1_000 / STEP_US).for_each(|_| self.feed(stick));
        (1..=6).for_each(|i| self.feed(stick * (1.0 - i as f32 / 6.0)));
        (0..60).for_each(|_| self.feed(Vec2::ZERO));
        self
    }
}

const RIGHT: Vec2 = Vec2::new(1.0, 0.0);
const LEFT: Vec2 = Vec2::new(-1.0, 0.0);
const DOWN: Vec2 = Vec2::new(0.0, 1.0);

#[test]
fn the_harder_the_flick_the_further_the_target() {
    let reached: Vec<f32> = [72, 56, 40, 28, 20, 12]
        .into_iter()
        .map(|rise_ms| {
            let mut rig = Rig::new(Vec2::new(100.0, 500.0), toolbar());
            rig.push(RIGHT, rise_ms, 20);
            assert_eq!(rig.landed, 1);
            rig.pointer.x
        })
        .collect();
    println!("flicks of 72, 56, 40, 28, 20 and 12 ms reach {reached:?}");
    assert!(reached.is_sorted(), "{reached:?}");
    assert!(reached[0] <= 400.0, "a gentle one goes less far, even at the rim: {reached:?}");
    assert!(reached[5] >= 900.0, "the hardest crosses most of the screen: {reached:?}");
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
    for (toward, wanted) in [(RIGHT, 3), (LEFT, 2), (DOWN, 1), (DOWN * -1.0, 0)] {
        let mut rig = Rig::new(Vec2::new(500.0, 500.0), around.clone());
        rig.push(toward, 40, 20);
        assert_eq!(rig.pointer, around[wanted].area.middle());
    }
    let mut rig = Rig::new(Vec2::new(500.0, 500.0), vec![around[2]]);
    rig.push(RIGHT, 40, 20);
    assert!(rig.pointer.x >= 500.0, "nothing that way, so no jump");
}

/// The owner of version 1.0: a slight push did nothing, and no flick went near.
#[test]
fn a_light_flick_goes_near_and_a_full_one_far() {
    for (every_us, tilts) in [(1_000, [0.35, 0.6, 1.0]), (4_000, [0.35, 0.6, 1.0]), (8_000, [0.35, 0.6, 1.0])]
    {
        let far = tilts.map(|tilt| {
            let targets: Vec<Target> = (1..=36).map(|i| button(i as f32 * 50.0, 500.0)).collect();
            let mut rig = Rig::new(Vec2::new(50.0, 500.0), targets);
            for ms in (0..400_000).step_by(every_us).map(|us| us as f32 / 1_000.0) {
                let out = if ms < 80.0 { (ms / 40.0).min(1.0) } else { 0.0 };
                rig.feed_every(RIGHT * tilt * out, every_us as u64);
            }
            assert_eq!(rig.landed, 1, "{tilt}");
            rig.pointer.x - 50.0
        });
        println!("light, half and full, every {every_us} us: {far:?}");
        assert!(
            (50.0..=100.0).contains(&far[0]) && (100.0..=300.0).contains(&far[1]) && far[2] >= 350.0,
            "{far:?}"
        );
    }
}

#[test]
fn a_light_flick_never_goes_far_and_always_does_something() {
    for targets in [vec![], vec![button(900.0, 500.0)]] {
        let mut rig = Rig::new(Vec2::new(300.0, 500.0), targets);
        rig.push(RIGHT * 0.4, 30, 40);
        assert_eq!(rig.landed, 0);
        assert!((325.0..400.0).contains(&rig.pointer.x), "{:?}", rig.pointer);
    }
}

#[test]
fn steering_is_never_a_flick() {
    // Light and held for a moment, or all the way but slow.
    for (tilt, rise_ms, hold_ms) in
        [(0.25, 20, 20), (0.4, 40, 130), (0.6, 40, 150), (0.8, 40, 200), (1.0, 40, 220), (1.0, 160, 90)]
    {
        let mut rig = Rig::new(Vec2::new(300.0, 520.0), toolbar());
        rig.wishes.magnet = 0.0;
        rig.push(RIGHT * tilt, rise_ms, hold_ms);
        assert_eq!(rig.landed, 0, "{tilt} in {rise_ms} ms, held for {hold_ms}");
        assert_eq!(rig.pointer.y, 520.0);
        if tilt < 0.7 {
            assert!(rig.pointer.x < 335.0, "{tilt}: {:?}", rig.pointer);
        }
    }
}

/// After steering, and after a flick.
#[test]
fn swinging_back_is_no_flick_the_other_way() {
    for hold_ms in [20, 400] {
        let mut rig = Rig::new(Vec2::new(300.0, 520.0), toolbar());
        rig.wishes.magnet = 0.0;
        (1..=10).for_each(|i| rig.feed(RIGHT * (i as f32 / 10.0)));
        (0..hold_ms / 4).for_each(|_| rig.feed(RIGHT));
        for tilt in [0.6, 0.1, -0.2, -0.38, -0.42, -0.38, -0.2, -0.05] {
            rig.feed(RIGHT * tilt);
        }
        let went = rig.pointer.x;
        (0..60).for_each(|_| rig.feed(Vec2::ZERO));
        assert_eq!(rig.landed, u32::from(hold_ms == 20));
        assert!(rig.pointer.x >= went, "{hold_ms}: {went} {:?}", rig.pointer);
    }
}

#[test]
fn holding_the_stick_crosses_buttons_without_stopping() {
    let (mut full, mut empty) =
        (Rig::new(Vec2::new(100.0, 500.0), toolbar()), Rig::new(Vec2::new(100.0, 500.0), vec![]));
    for i in 0..400 {
        let stick = RIGHT * (i as f32 / 40.0).min(0.9);
        full.feed(stick);
        empty.feed(stick);
        assert_eq!(full.pointer, empty.pointer);
    }
    assert!(full.pointer.x > 700.0);
}

#[test]
fn a_full_push_that_is_held_gets_faster() {
    let mut rig = Rig::new(Vec2::new(0.0, 500.0), vec![]);
    (0..50).for_each(|_| rig.feed(RIGHT));
    let first = rig.pointer.x;
    (0..200).for_each(|_| rig.feed(RIGHT));
    let before = rig.pointer.x;
    (0..50).for_each(|_| rig.feed(RIGHT));
    assert!(rig.pointer.x - before > 1.7 * first, "{first} and then {}", rig.pointer.x - before);
}

#[test]
fn coming_to_rest_beside_a_button_takes_the_last_pixels() {
    let beside = |magnet: f32, x: f32| {
        let mut rig = Rig::new(Vec2::new(x, 500.0), vec![button(900.0, 500.0)]);
        rig.wishes.magnet = magnet;
        (0..10).for_each(|_| rig.feed(RIGHT * 0.2));
        (0..80).for_each(|_| rig.feed(Vec2::ZERO));
        (rig.pointer.x, rig.landed)
    };
    let (x, felt) = beside(0.3, 855.0);
    assert!((860.0..870.0).contains(&x) && felt == 0, "just inside, and quietly: {x}");
    assert!(beside(0.3, 840.0).0 < 842.0, "not from further away");
    assert!(beside(1.0, 840.0).0 > 860.0, "unless they want more of it");
    assert!(beside(0.0, 855.0).0 < 857.0, "or nothing at all");
}

#[test]
fn a_stick_that_only_rests_moves_nothing_for_a_magnet() {
    let mut rig = Rig::new(Vec2::new(855.0, 500.0), vec![button(900.0, 500.0)]);
    (0..500).for_each(|_| rig.feed(Vec2::ZERO));
    assert_eq!(rig.pointer.x, 855.0);
}

#[test]
fn without_targets_or_with_jumps_off_the_stick_just_moves_the_pointer() {
    for (targets, jumps) in [(vec![], true), (toolbar(), false)] {
        let mut rig = Rig::new(Vec2::new(350.0, 520.0), targets);
        rig.jumps = jumps;
        rig.push(RIGHT, 40, 20);
        assert_eq!(rig.landed, 0);
        assert!((352.0..430.0).contains(&rig.pointer.x), "{:?}", rig.pointer);
        assert_eq!(rig.pointer.y, 520.0);
    }
}

#[test]
fn a_second_flick_during_a_glide_goes_on_from_the_target() {
    let mut rig = Rig::new(Vec2::new(100.0, 500.0), toolbar());
    for _ in 0..2 {
        (1..=17).for_each(|i| rig.feed(RIGHT * (i as f32 / 17.0)));
        rig.feed(Vec2::ZERO);
    }
    let glides = rig.pointer.x;
    (0..60).for_each(|_| rig.feed(Vec2::ZERO));
    let mut once = Rig::new(Vec2::new(100.0, 500.0), toolbar());
    once.push(RIGHT, 68, 0);
    assert!(glides < rig.pointer.x && rig.pointer.x > once.pointer.x, "{:?} {:?}", rig.pointer, once.pointer);
}

#[test]
fn a_long_list_line_is_entered_straight_below_the_pointer() {
    let line = Target::new(Area::new(100.0, 600.0, 1100.0, 630.0), TargetKind::Click);
    let mut rig = Rig::new(Vec2::new(300.0, 500.0), vec![line]);
    rig.push(DOWN, 60, 20);
    assert_eq!(rig.pointer, Vec2::new(300.0, 615.0));
}

#[test]
fn a_worn_stick_that_never_quite_rests_does_nothing() {
    let mut rig = Rig::new(Vec2::new(300.0, 500.0), toolbar());
    (0..500).for_each(|i| rig.feed(Vec2::new(0.1 + 0.015 * (i as f32).sin(), 0.03)));
    assert_eq!(rig.pointer, Vec2::new(300.0, 500.0));
}

#[test]
fn broken_stick_values_do_nothing() {
    let mut rig = Rig::new(Vec2::new(300.0, 500.0), toolbar());
    rig.feed(Vec2::new(f32::NAN, 1.0));
    rig.feed(Vec2::new(f32::INFINITY, 0.0));
    assert_eq!(rig.pointer, Vec2::new(300.0, 500.0));
}

/// A released stick swings a little past the middle.
#[test]
fn a_stick_swinging_back_past_the_middle_does_not_move_anything() {
    let mut rig = Rig::new(Vec2::new(300.0, 500.0), toolbar());
    (1..=10).for_each(|i| rig.feed(RIGHT * (i as f32 / 10.0)));
    for tilt in [0.9, 0.5, 0.1, -0.12, -0.25, -0.33, -0.28, -0.16, -0.05, 0.0] {
        rig.feed(RIGHT * tilt);
    }
    (0..60).for_each(|_| rig.feed(Vec2::ZERO));
    assert_eq!(rig.landed, 1);
    assert_eq!((rig.pointer.x as i32 % 100, rig.pointer.y), (0, 500.0), "still in the middle of a button");
}

/// Bluetooth and cables bring between 125 and 1000 readings a second.
#[test]
fn a_flick_means_the_same_however_often_the_controller_reports() {
    for rise_ms in [24_u64, 40, 64] {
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
                assert_eq!(rig.landed, 1);
                rig.pointer.x
            })
            .collect();
        println!("{rise_ms} ms: {reached:?}");
        let (least, most) = reached.iter().fold((f32::MAX, 0.0_f32), |(a, b), x| (a.min(*x), b.max(*x)));
        assert!(most / least < 1.6, "{rise_ms} ms: {reached:?}");
    }
}

#[test]
fn going_on_without_a_click_does_not_come_back_to_the_same_thing() {
    let pair = vec![button(300.0, 500.0), button(420.0, 500.0)];
    let mut rig = Rig::new(Vec2::new(300.0, 500.0), pair);
    rig.push(RIGHT, 60, 10);
    assert_eq!(rig.pointer.x, 420.0);
    rig.push(LEFT, 60, 10);
    assert_eq!(rig.pointer.x, 300.0, "but there is always somewhere to go");
}

#[test]
fn what_it_learned_decides_between_two_equally_good_ones() {
    let up_and_down = vec![button(600.0, 440.0), button(600.0, 560.0)];
    for (often, wanted) in [(0, 440.0), (1, 560.0)] {
        let mut rig = Rig::new(Vec2::new(300.0, 500.0), up_and_down.clone());
        let desk = Desk { pointer: rig.pointer, screen: SCREEN, targets: &up_and_down, program: 1 };
        (0..5).for_each(|_| rig.habits.clicked(&desk, &up_and_down[often]));
        rig.push(RIGHT, 40, 20);
        assert_eq!(rig.pointer.y, wanted);
    }
}

#[test]
fn the_frame_shows_where_a_flick_went_and_nothing_else() {
    let mut rig = Rig::new(Vec2::new(300.0, 520.0), toolbar());
    (0..200).for_each(|_| rig.feed(RIGHT * 0.5));
    assert_eq!(rig.lock.aim(rig.time_us), None, "steering over buttons shows nothing");
    (0..60).for_each(|_| rig.feed(Vec2::ZERO));
    rig.pointer = Vec2::new(300.0, 500.0);
    (1..=10).for_each(|i| rig.feed(RIGHT * (i as f32 / 10.0)));
    (0..5).for_each(|_| rig.feed(Vec2::ZERO));
    assert!(rig.lock.aim(rig.time_us).is_some(), "from the start of the glide");
    (0..300).for_each(|_| rig.feed(Vec2::ZERO));
    assert_eq!(rig.lock.aim(rig.time_us), None, "and not for long");
}

/// Somebody wants the upper of two things and gets the lower one, corrects it
/// and clicks.
#[test]
fn a_mistake_that_was_corrected_is_not_made_again() {
    let up_and_down = vec![button(600.0, 455.0), button(600.0, 540.0)];
    let mut rig = Rig::new(Vec2::new(300.0, 500.0), up_and_down.clone());
    let mut mistakes = 0;
    for _ in 0..6 {
        rig.pointer = Vec2::new(300.0, 500.0);
        rig.push(RIGHT, 40, 20);
        if rig.pointer.y > 500.0 {
            mistakes += 1;
            rig.push(DOWN * -1.0, 60, 10);
        }
        assert_eq!(rig.pointer.y, 455.0);
        let desk = Desk { pointer: rig.pointer, screen: SCREEN, targets: &up_and_down, program: 1 };
        rig.lock.clicked(rig.pointer, rig.time_us, &desk, &mut rig.habits);
        rig.time_us += 1_500_000;
    }
    assert_eq!(mistakes, 1);
}

#[test]
fn going_to_a_guess_is_not_stopped_by_the_press_that_asked_for_it() {
    let targets = toolbar();
    let mut rig = Rig::new(Vec2::new(300.0, 520.0), targets.clone());
    (0..5).for_each(|_| rig.feed(Vec2::ZERO));
    let desk = Desk { pointer: rig.pointer, screen: SCREEN, targets: &targets, program: 1 };
    rig.lock.go_to(targets[11], rig.time_us, &desk);
    (0..10).for_each(|_| rig.feed(RIGHT * 0.3));
    (0..30).for_each(|_| rig.feed(Vec2::ZERO));
    assert_eq!((rig.pointer, rig.landed), (targets[11].area.middle(), 1));
}
