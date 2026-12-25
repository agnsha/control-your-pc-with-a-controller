use super::*;
use model::TargetKind;

const RIGHT: Vec2 = Vec2::new(1.0, 0.0);
const SCREEN: Area = Area::new(0.0, 0.0, 1_920.0, 1_080.0);

/// A row of things, far apart from each other.
fn row(count: usize) -> Vec<Target> {
    let at = |i: usize| Area::new(i as f32 * 150.0, 500.0, i as f32 * 150.0 + 60.0, 530.0);
    (0..count).map(|i| Target::new(at(i), TargetKind::Click)).collect()
}

fn click(habits: &mut Habits, program: u64, target: &Target) {
    let desk = Desk { targets: &[*target], screen: SCREEN, program, pointer: Vec2::ZERO };
    habits.clicked(&desk, target);
}

/// Shares of the things, from the first to the last.
fn shares(habits: &Habits, program: u64, targets: &[Target]) -> Vec<f32> {
    let desk = Desk { targets, screen: SCREEN, program, pointer: Vec2::ZERO };
    habits.likely(&desk).into_iter().map(f32::exp).collect()
}

#[test]
fn a_person_who_always_pushes_too_little_is_understood_after_a_while() {
    let mut habits = Habits::default();
    for _ in 0..60 {
        let start = Start { from: Vec2::ZERO, toward: RIGHT, wanted: 200.0, share: 0.5 };
        habits.learn(start, Vec2::new(300.0, 30.0), 1.0);
    }
    assert!((habits.stretch(0.5) - 1.5).abs() < 0.05, "{}", habits.stretch(0.5));
    let meant = habits.straighten(RIGHT);
    assert!((meant.y / meant.x - 0.1).abs() < 0.02, "{meant:?}");
    let up = Vec2::new(0.0, -1.0);
    assert_eq!(habits.straighten(up), up, "nothing is known about this way");
}

#[test]
fn the_first_flicks_teach_the_most() {
    let mut habits = Habits::default();
    let start = Start { from: Vec2::ZERO, toward: RIGHT, wanted: 200.0, share: 0.5 };
    let mut steps = Vec::new();
    for _ in 0..12 {
        let before = habits.stretch(0.5);
        habits.learn(start, Vec2::new(300.0, 0.0), 1.0);
        steps.push(habits.stretch(0.5) - before);
    }
    assert!(steps[0] > 0.1 && steps[0] > steps[5] * 3.0, "{steps:?}");
}

#[test]
fn a_shaky_hand_and_a_steady_one_are_told_apart() {
    let after = |wobble: f32| {
        let mut habits = Habits::default();
        for i in 0..200 {
            let start = Start { from: Vec2::ZERO, toward: RIGHT, wanted: 300.0, share: 0.5 };
            let side = if i % 2 == 0 { wobble } else { -wobble };
            habits.learn(start, turned(RIGHT, side) * 300.0 * (side * 2.0).exp(), 1.0);
        }
        habits.off()
    };
    let (steady, shaky) = (after(0.03), after(0.25));
    assert!(steady.x < lock_on::ANGLE_SPREAD && shaky.x > lock_on::ANGLE_SPREAD, "{steady:?} {shaky:?}");
    assert!(steady.y < shaky.y, "{steady:?} {shaky:?}");
}

#[test]
fn what_very_fast_means_follows_the_hand() {
    for usual in [25.0, 60.0] {
        let mut habits = Habits::default();
        for i in 0..200 {
            habits.pushed(usual * (0.8 + (i % 10) as f32 * 0.04));
        }
        let needs = habits.swipe_speed();
        assert!((1.2..1.6).contains(&(needs / usual)), "{usual}: {needs}");
        habits.not_a_swipe(needs * 1.2);
        assert!(habits.swipe_speed() > needs, "a mistake makes it more careful");
    }
}

#[test]
fn light_and_hard_pushes_are_learned_apart_and_so_is_each_way() {
    let ways = [RIGHT, Vec2::new(0.0, 1.0), Vec2::new(-1.0, 0.0), Vec2::new(0.0, -1.0)];
    for (nth, toward) in ways.into_iter().enumerate() {
        let mut habits = Habits::default();
        for i in 0..400 {
            // Light pushes fall short, hard ones go too far, and all lean to
            // one side.
            let (share, times) = if i % 2 == 0 { (0.2, 1.3) } else { (0.8, 0.77) };
            let start = Start { from: Vec2::new(500.0, 400.0), toward, wanted: 200.0, share };
            habits.learn(start, start.from + turned(toward, 0.1) * (200.0 * times), 1.0);
        }
        assert!((habits.stretch(0.2) - 1.3).abs() < 0.08, "{}", habits.stretch(0.2));
        assert!((habits.stretch(0.8) - 0.77).abs() < 0.08, "{}", habits.stretch(0.8));
        for (other, way) in ways.into_iter().enumerate() {
            let turn = turn_between(way, habits.straighten(way));
            let wanted = if other == nth { 0.1 } else { 0.0 };
            assert!((turn - wanted).abs() < 0.01, "{nth} {other}: {turn}");
        }
    }
}

#[test]
fn a_mistaken_flick_moves_the_limit_half_way_above_it() {
    let mut habits = Habits::default();
    let needs = habits.swipe_speed();
    let speed = needs * 1.3;
    habits.not_a_swipe(speed);
    let expected = (needs * speed * 1.03).sqrt();
    assert!((habits.swipe_speed() / expected - 1.0).abs() < 0.001, "{}", habits.swipe_speed());
    habits.not_a_swipe(needs * 0.5);
    assert!((habits.swipe_speed() / expected - 1.0).abs() < 0.001, "never easier");
}

#[test]
fn a_click_somewhere_else_teaches_nothing() {
    let mut habits = Habits::default();
    let start = Start { from: Vec2::ZERO, toward: RIGHT, wanted: 200.0, share: 0.5 };
    habits.learn(start, Vec2::new(-300.0, 0.0), 1.0);
    habits.learn(start, Vec2::new(5_000.0, 0.0), 1.0);
    habits.learn(start, Vec2::ZERO, 1.0);
    assert!(habits.is_empty());
}

#[test]
fn at_first_only_looks_count_and_all_shares_are_one_together() {
    let mut targets = row(5);
    targets[3].likely = 1.0;
    let all = shares(&Habits::default(), 1, &targets);
    assert!((all.iter().sum::<f32>() - 1.0).abs() < 1e-4, "{all:?}");
    assert!(all[3] > all[0] && all[0] == all[1], "{all:?}");
    assert!(all[3] < all[0] * 2.0, "looks alone decide little: {all:?}");
}

#[test]
fn what_is_clicked_often_next_or_nearby_becomes_likely() {
    let mut habits = Habits::default();
    let targets = row(8);
    for _ in 0..5 {
        click(&mut habits, 1, &targets[1]);
        click(&mut habits, 1, &targets[2]);
    }
    click(&mut habits, 1, &targets[1]);
    let all = shares(&habits, 1, &targets);
    assert!(all[2] > all[1] * 2.0, "the third always follows the second: {all:?}");
    assert!(all[1] > all[0], "{all:?}");
    let other = shares(&habits, 2, &targets);
    assert!(other.iter().all(|p| (p - 0.125).abs() < 1e-4), "another program: {other:?}");
    // Something new where the clicks usually go.
    let mut moved = row(8);
    moved.iter_mut().for_each(|t| t.mark ^= 77);
    let all = shares(&habits, 1, &moved);
    assert!(all[1] > all[5] && all[2] > all[5], "{all:?}");
}

#[test]
fn a_place_that_was_not_meant_gets_unlikely_until_it_is_clicked() {
    let mut habits = Habits::default();
    let targets = row(6);
    click(&mut habits, 1, &targets[0]);
    let before = shares(&habits, 1, &targets)[4];
    (0..9).for_each(|_| habits.not_this(1, targets[4].mark));
    let after = shares(&habits, 1, &targets)[4];
    assert!(after < before * 0.1 && after > 0.0, "{before} {after}");
    click(&mut habits, 1, &targets[4]);
    assert!(shares(&habits, 1, &targets)[4] > before);
}

#[test]
fn a_new_habit_takes_over_from_an_old_one() {
    let mut habits = Habits::default();
    let targets = row(6);
    follow(&mut habits, 1, &targets, &[1; 60]);
    let mut needed = 0;
    while shares(&habits, 1, &targets)[4] < shares(&habits, 1, &targets)[1] {
        follow(&mut habits, 1, &targets, &[4]);
        needed += 1;
        assert!(needed < 60);
    }
    println!("{needed} clicks");
    assert!(needed < 40, "{needed}");
}

#[test]
fn the_days_are_counted_and_old_ones_go() {
    let mut habits = Habits::default();
    for day in 100..130 {
        habits.set_day(day);
        habits.reached(1, 1);
        habits.reached(1, 3);
        habits.reached(0, 1);
    }
    let days = habits.days();
    assert_eq!(days.len(), tune::DAYS);
    assert_eq!(days.last(), Some(&Day { day: 129, meant: 2, first: 1 }));
    assert_eq!(habits.practice().meant, 30, "practice is counted apart");
    assert_eq!(Habits::from_text(&habits.to_text()).map(|h| h.days), Some(days.to_vec()));
}

#[test]
fn the_program_used_least_is_forgotten_first() {
    let mut habits = Habits::default();
    let targets = row(2);
    (0..5).for_each(|_| click(&mut habits, 1, &targets[0]));
    for program in 2..tune::PROGRAMS as u64 + 10 {
        click(&mut habits, program, &targets[0]);
        click(&mut habits, program, &targets[1]);
    }
    assert!(habits.programs.contains_key(&1));
    assert_eq!(habits.programs.len(), tune::PROGRAMS);
}

#[test]
fn it_reads_back_as_written_and_a_damaged_file_does_not() {
    let mut habits = Habits::default();
    let targets = row(12);
    for i in 0..3_000_usize {
        click(&mut habits, i as u64 % 9, &targets[i * 7 % 12]);
        habits.not_this(i as u64 % 9, targets[i % 12].mark);
    }
    let start = Start { from: Vec2::ZERO, toward: RIGHT, wanted: 200.0, share: 0.5 };
    habits.learn(start, Vec2::new(250.0, 10.0), 0.5);
    let again = Habits::from_text(&habits.to_text()).unwrap();
    assert_eq!(again.to_text(), habits.to_text());
    let near = |a: Vec<f32>, b: Vec<f32>| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 0.02);
    assert!(near(shares(&again, 4, &targets), shares(&Habits { last: [None; 3], ..habits }, 4, &targets)));
    for damaged in ["", "habits 4", "habits 3\npushes NaN 0 0 0 0 0 0", "habits 3\noften 1 1", "habits 3\n\n"]
    {
        assert_eq!(Habits::from_text(damaged), None, "{damaged:?}");
    }
}

#[test]
fn the_file_of_version_0_3_keeps_what_it_knows_about_the_hand() {
    let old = "habits 1\npushes 0.200 0.100 0.010 0.020 0.030 0.040 0.500\nprogram a\noften b 2.00\nnext b c 1.00\nnot d 1.00\n";
    let habits = Habits::from_text(old).unwrap();
    assert!((habits.turns[1] - 0.02).abs() < 1e-6 && (habits.fast - 0.5).abs() < 1e-6);
    assert_eq!((habits.gain, habits.span), (0.0, 0.0), "distances are asked for another way now");
    assert!(habits.programs.is_empty(), "the marks are made another way now");
}

#[test]
fn the_file_of_version_1_0_keeps_all_but_the_practice() {
    let old = "habits 2\npushes -0.600 -1.100 0.010 0.020 0.030 0.040 0.500 0.177 0.343 313.5\nday 20812 319 186\n\
        program a\noften b 2.00\npart 21 2.00\nnext 0 b 1.00\nnext b c 1.00\nnot d 1.00\n\
        program cbf29ce484222325\noften e 9.00\nnext e e1 5.00\n";
    let habits = Habits::from_text(old).unwrap();
    assert!((habits.turns[1] - 0.02).abs() < 1e-6 && (habits.off.x - 0.177).abs() < 1e-6);
    assert_eq!((habits.gain, habits.span, habits.flicks), (0.0, 0.0, 0.0), "distances start anew");
    assert_eq!(habits.days, [Day { day: 20_812, meant: 319, first: 186 }]);
    assert_eq!(habits.programs.keys().copied().collect::<Vec<_>>(), [0xa]);
    assert_eq!(habits.programs[&0xa].next.len(), 2);
    assert_eq!(Habits::from_text(&habits.to_text()), Some(habits));
}

/// A row in which each thing stands for itself, and the clicks on it.
fn follow(habits: &mut Habits, program: u64, targets: &[Target], clicks: &[usize]) {
    for i in clicks {
        let desk = Desk { targets, screen: SCREEN, program, pointer: Vec2::ZERO };
        habits.clicked(&desk, &targets[*i]);
    }
}

fn next(habits: &Habits, program: u64, targets: &[Target]) -> (usize, f32) {
    let desk = Desk { targets, screen: SCREEN, program, pointer: Vec2::ZERO };
    let (target, sure) = habits.next_guess(&desk).unwrap();
    (targets.iter().position(|t| *t == target).unwrap(), sure)
}

#[test]
fn the_next_thing_is_known_after_one_time_and_sure_after_a_few() {
    let mut habits = Habits::default();
    let targets = row(12);
    follow(&mut habits, 1, &targets, &[1, 4, 9, 2, 1]);
    let (once, sure) = next(&habits, 1, &targets);
    assert!(once == 4 && sure < tune::SHOWN_FROM, "{once} {sure}");
    follow(&mut habits, 1, &targets, &[4, 9, 2, 1, 4, 9, 2, 1]);
    let (known, sure) = next(&habits, 1, &targets);
    assert!(known == 4 && sure > tune::SHOWN_FROM, "{known} {sure}");
    follow(&mut habits, 1, &targets, &[7]);
    assert_eq!(next(&habits, 1, &targets).0, 4, "something else in between is no reason to forget it");
    follow(&mut habits, 1, &targets, &[4, 9, 2, 1, 5, 9, 2, 1, 5, 9, 2, 1, 5, 9, 2, 1]);
    assert_eq!(next(&habits, 1, &targets).0, 5, "a new way takes over from the old one");
}

#[test]
fn what_comes_next_is_known_from_one_program_to_another() {
    let mut habits = Habits::default();
    let targets = row(12);
    for _ in 0..4 {
        follow(&mut habits, 1, &targets, &[1]);
        follow(&mut habits, 2, &targets, &[8]);
        follow(&mut habits, 1, &targets, &[3]);
        follow(&mut habits, 2, &targets, &[5]);
    }
    follow(&mut habits, 1, &targets, &[1]);
    let (known, sure) = next(&habits, 2, &targets);
    assert!(known == 8 && sure > tune::SHOWN_FROM, "{known} {sure}");
    follow(&mut habits, 2, &targets, &[8]);
    assert_eq!(next(&habits, 1, &targets).0, 3);
}

#[test]
fn guesses_are_worth_showing_once_they_were_right_and_until_they_are_not() {
    let mut habits = Habits::default();
    let targets = row(12);
    assert!(!habits.is_worth_showing(), "nothing is shown to somebody new");
    follow(&mut habits, 1, &targets, &[1, 4, 9, 1, 4, 9, 1, 4, 9, 1, 4, 9, 1, 4, 9]);
    assert!(habits.is_worth_showing());
    follow(&mut habits, 1, &targets, &[1, 7, 9, 3, 4, 2, 1, 8, 9, 5, 4, 6, 1, 3, 9, 2]);
    assert!(!habits.is_worth_showing(), "{}", habits.right);
}

#[test]
fn practice_and_unknown_programs_teach_no_habits() {
    let mut habits = Habits::default();
    let targets = row(4);
    follow(&mut habits, 0, &targets, &[1, 2, 1, 2]);
    habits.not_this(0, targets[3].mark);
    habits.reached(0, 1);
    assert!(habits.is_empty() && habits.days().is_empty() && habits.known() == 0.0);
}

#[test]
fn a_guess_is_never_what_was_just_clicked_nor_one_of_many_that_look_the_same() {
    let mut habits = Habits::default();
    let mut targets = row(6);
    follow(&mut habits, 1, &targets, &[1, 4, 1, 4, 1, 4, 1]);
    assert_eq!(next(&habits, 1, &targets).0, 4);
    follow(&mut habits, 1, &targets, &[4]);
    assert_ne!(next(&habits, 1, &targets).0, 4);
    follow(&mut habits, 1, &targets, &[1]);
    let mark = targets[4].mark;
    targets.iter_mut().skip(2).for_each(|t| t.mark = mark);
    assert!(next(&habits, 1, &targets).1 < tune::SHOWN_FROM);
}

#[test]
fn a_full_memory_loses_the_oldest_steps_and_not_the_latest() {
    let mut habits = Habits::default();
    let mut targets = row(12);
    for page in 0..200_u64 {
        targets.iter_mut().zip(1..).for_each(|(t, i)| t.mark = page * 100 + i);
        follow(&mut habits, 1, &targets, &[0, 5, 3, 7]);
        habits = Habits { last: habits.last, ..Habits::from_text(&habits.to_text()).unwrap() };
    }
    assert!(habits.programs[&1].next.len() > tune::STEPS / 2, "{}", habits.programs[&1].next.len());
    follow(&mut habits, 1, &targets, &[0]);
    assert_eq!(next(&habits, 1, &targets).0, 5);
}
