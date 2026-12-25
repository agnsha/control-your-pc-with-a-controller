use super::*;
use model::{ButtonSet, Link, PadAbilities, PadFamily};

const PAD: PadId = PadId(3);

fn connected(gyro: bool) -> Collector {
    let mut collector = Collector::default();
    let info = PadInfo {
        id: PAD,
        name: "Test pad".into(),
        family: PadFamily::DualShock4,
        abilities: PadAbilities { gyro, ..PadAbilities::default() },
        link: Link::Wireless,
    };
    collector.connect(&info, 0, &mut Vec::new());
    collector
}

fn feed(collector: &mut Collector, now_us: u64, changes: &[Change]) -> Vec<PadEvent> {
    let mut out = Vec::new();
    for change in changes {
        collector.change(PAD, *change, now_us, &mut out);
    }
    out
}

fn records(events: &[PadEvent]) -> Vec<PadRecord> {
    events.iter().filter_map(|e| if let PadEvent::Record(r) = e { Some(*r) } else { None }).collect()
}

fn gyro(x: f32, sensor_us: u64) -> Change {
    Change::Gyro { rate: Vec3::new(x, 0.0, 0.0), sensor_us }
}

const PULL: Change = Change::Accel { pull: Vec3::new(0.0, 1.0, 0.0) };

#[test]
fn changes_that_arrive_together_become_one_reading() {
    let mut pads = connected(true);
    let events = feed(
        &mut pads,
        4_000,
        &[
            Change::Button(Button::Top, true),
            Change::StickX(Side::Left, 0.5),
            Change::StickY(Side::Right, -0.25),
            Change::Trigger(Side::Right, 0.75),
            gyro(12.0, 4_000),
            PULL,
            Change::Finished,
        ],
    );
    let [reading] = records(&events)[..] else { panic!("{events:?}") };
    assert_eq!(reading.time_us, 4_000);
    assert_eq!(reading.buttons, ButtonSet::EMPTY.with(Button::Top));
    assert_eq!(reading.left_stick, Vec2::new(0.5, 0.0));
    assert_eq!(reading.right_stick, Vec2::new(0.0, -0.25));
    assert_eq!(reading.right_trigger, 0.75);
    let motion = reading.motion.unwrap();
    assert_eq!(motion.gyro.x, 12.0);
    assert_eq!(motion.accel, Some(Vec3::new(0.0, 1.0, 0.0)));
}

#[test]
fn two_readings_in_one_bluetooth_burst_stay_apart() {
    let mut pads = connected(true);
    let events = feed(
        &mut pads,
        9_000,
        &[
            Change::Button(Button::Top, true),
            gyro(1.0, 4_000),
            PULL,
            Change::Button(Button::Top, false),
            gyro(2.0, 8_000),
            PULL,
            Change::Finished,
        ],
    );
    let [first, second] = records(&events)[..] else { panic!("{events:?}") };
    assert!(first.buttons.has(Button::Top));
    assert_eq!(first.motion.unwrap().sensor_time_us, 4_000);
    assert!(!second.buttons.has(Button::Top));
    assert_eq!(second.motion.unwrap().sensor_time_us, 8_000);
}

#[test]
fn bursts_without_an_accelerometer_stay_apart_too() {
    let mut pads = connected(true);
    let events = feed(&mut pads, 9_000, &[gyro(1.0, 1), gyro(2.0, 2), Change::Finished]);
    assert_eq!(records(&events).len(), 2);
}

#[test]
fn motion_is_reported_once_and_not_repeated() {
    let mut pads = connected(true);
    feed(&mut pads, 4_000, &[gyro(5.0, 4_000), PULL, Change::Finished]);
    let events = feed(&mut pads, 5_000, &[Change::Button(Button::Left, true), Change::Finished]);
    assert_eq!(records(&events)[0].motion, None);
}

#[test]
fn nothing_new_means_no_reading() {
    let mut pads = connected(true);
    assert!(feed(&mut pads, 4_000, &[Change::Finished]).is_empty());
}

#[test]
fn a_quiet_xbox_pad_is_repeated_and_never_counts_as_lost() {
    let mut pads = connected(false);
    feed(&mut pads, 1_000, &[Change::Button(Button::Left, true), Change::Finished]);
    let mut out = Vec::new();
    for ms in 1..1_000 {
        pads.tick(ms * 1_000, &mut out);
    }
    assert!((120..=130).contains(&out.len()), "{}", out.len());
    let last = records(&out).pop().unwrap();
    assert_eq!(records(&out).len(), out.len(), "only readings");
    assert!(last.buttons.has(Button::Left), "still held");
}

#[test]
fn a_silent_gyro_pad_is_lost_once_and_comes_back_by_itself() {
    let mut pads = connected(true);
    feed(&mut pads, 1_000, &[gyro(0.0, 1), PULL, Change::Finished]);
    let mut out = Vec::new();
    for ms in 1..600 {
        pads.tick(ms * 1_000, &mut out);
    }
    assert_eq!(out.iter().filter(|e| **e == PadEvent::Lost(PAD)).count(), 1);
    assert_eq!(out.last(), Some(&PadEvent::Lost(PAD)), "no readings while it is gone");
    let back = feed(&mut pads, 700_000, &[gyro(0.0, 2), PULL, Change::Finished]);
    assert!(matches!(back[..], [PadEvent::Connected(_), PadEvent::Record(_)]), "{back:?}");
}

#[test]
fn unplugging_reports_the_loss_once() {
    let mut pads = connected(true);
    let mut out = Vec::new();
    pads.tick(300_000, &mut out);
    pads.disconnect(PAD, &mut out);
    pads.disconnect(PAD, &mut out);
    assert_eq!(out, [PadEvent::Lost(PAD)]);
}

#[test]
fn fingers_come_and_go() {
    let mut pads = connected(true);
    let at = Vec2::new(0.2, 0.8);
    let events =
        feed(&mut pads, 1, &[Change::Finger(1, Some(at)), Change::Finger(7, Some(at)), Change::Finished]);
    assert_eq!(records(&events)[0].touches, [None, Some(Touch { at })]);
    let events = feed(&mut pads, 2, &[Change::Finger(1, None), Change::Finished]);
    assert_eq!(records(&events)[0].touches, [None, None]);
}

#[test]
fn changes_from_an_unknown_pad_are_ignored() {
    let mut out = Vec::new();
    Collector::default().change(PAD, Change::Finished, 0, &mut out);
    assert!(out.is_empty());
}
