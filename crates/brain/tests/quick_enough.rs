//! Choosing a target has to fit in between two readings.

use brain::{Brain, Desk, News, Preferences};
use model::{Area, PadAbilities, PadId, PadRecord, Target, TargetKind, Vec2};
use std::time::{Duration, Instant};

#[test]
fn a_flick_among_two_thousand_targets_is_decided_in_time() {
    let targets: Vec<Target> = (0..2_000_u16)
        .map(|i| (f32::from(i % 60) * 32.0, f32::from(i / 60) * 32.0))
        .map(|(x, y)| Target { area: Area::new(x, y, x + 24.0, y + 24.0), kind: TargetKind::Click })
        .collect();
    let screen = Area::new(0.0, 0.0, 1920.0, 1080.0);
    let desk = Desk { pointer: Vec2::new(900.0, 500.0), screen, targets: &targets };
    let mut brain = Brain::new(Preferences { aim_speed: 2, lock_on: true });
    brain.happened(News::PadBack(PadAbilities::default()));

    let mut times = Vec::new();
    for i in 0..2_000_u64 {
        // Out for a while, back for a while: a flick every 20 readings.
        let push = if i % 20 < 10 { 1.0 } else { 0.0 };
        let record = PadRecord {
            right_stick: Vec2::new(push, 0.0),
            ..PadRecord::at_rest(PadId(1), 1_000_000 + i * 4_000)
        };
        let started = Instant::now();
        std::hint::black_box(brain.step(&record, Vec2::ZERO, &desk));
        times.push(started.elapsed());
    }
    times.sort_unstable();
    let slow = times.get(times.len() * 99 / 100).copied().unwrap_or_default();
    println!("99 of 100 readings were decided within {slow:?}");
    // The build with checks on is some ten times slower than the real one.
    assert!(slow < Duration::from_millis(2), "{slow:?}");
}
