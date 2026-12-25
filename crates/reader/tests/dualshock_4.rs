//! A DualShock 4 over Bluetooth and by cable, through the controller
//! library's own code for it.
#![cfg(not(windows))]
#![allow(clippy::unwrap_used)]

mod fake;

use fake::{Wire, pad, plug, unplug, unplug_all};
use model::{Button, Feel, Link, PadEvent, PadId, PadInfo, PadRecord, Vec2};
use reader::Reader;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// The library exists once in a process, so the tests take turns.
static TURN: Mutex<()> = Mutex::new(());

struct Desk {
    reader: Reader,
    _turn: MutexGuard<'static, ()>,
}

impl Desk {
    fn new() -> Self {
        let turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
        unplug_all();
        Self { reader: Reader::open().unwrap(), _turn: turn }
    }

    fn for_ms(&mut self, ms: u64) -> Vec<PadEvent> {
        let until = Instant::now() + Duration::from_millis(ms);
        let mut all = Vec::new();
        while Instant::now() < until {
            self.reader.wait(&mut all);
        }
        all
    }
}

fn connected(events: &[PadEvent]) -> Vec<PadInfo> {
    events
        .iter()
        .filter_map(|e| if let PadEvent::Connected(i) = e { Some(i.clone()) } else { None })
        .collect()
}

fn lost(events: &[PadEvent]) -> Vec<PadId> {
    events.iter().filter_map(|e| if let PadEvent::Lost(id) = e { Some(*id) } else { None }).collect()
}

fn readings(events: &[PadEvent]) -> Vec<PadRecord> {
    events.iter().filter_map(|e| if let PadEvent::Record(r) = e { Some(*r) } else { None }).collect()
}

/// Turning in degrees a second, on average over the readings that have it.
fn turning(events: &[PadEvent]) -> (usize, f32) {
    let rates: Vec<f32> = readings(events).iter().filter_map(|r| r.motion).map(|m| m.gyro.y).collect();
    (rates.len(), rates.iter().sum::<f32>() / rates.len().max(1) as f32)
}

#[test]
fn over_bluetooth_everything_arrives() {
    for as_windows in [false, true] {
        let mut desk = Desk::new();
        let i = plug(Wire::Bluetooth, |p| (p.gyro, p.as_windows) = ([0, 160, 0], as_windows));
        let events = desk.for_ms(400);
        let [info] = &connected(&events)[..] else { panic!("{:?}", connected(&events)) };
        assert_eq!(info.link, Link::Wireless);
        let can = info.abilities;
        assert!(can.gyro && can.accelerometer && can.touchpad && can.light && can.rumble, "{can:?}");
        assert!(lost(&events).is_empty());
        let (count, rate) = turning(&events);
        assert!(count > 40, "{count} readings with motion");
        assert!((rate - 10.0).abs() < 0.3, "{rate} degrees a second");
        assert!(
            events.contains(&PadEvent::Battery { pad: info.id, percent: 75, charging: false }),
            "battery"
        );

        pad(i, |p| {
            p.buttons = [8 | 0x20, 0x01, 0];
            p.left_stick = (255, 128);
            p.finger = Some((960, 460));
        });
        let last = *readings(&desk.for_ms(100)).last().unwrap();
        assert!(last.buttons.has(Button::Bottom) && last.buttons.has(Button::L1), "{last:?}");
        assert!(last.left_stick.x > 0.99);
        let finger = last.touches[0].unwrap().at;
        assert!(finger.distance(Vec2::new(0.5, 0.5)) < 0.01, "{finger:?}");
    }
}

#[test]
fn over_bluetooth_it_feels_and_shines() {
    let mut desk = Desk::new();
    let i = plug(Wire::Bluetooth, |_| {});
    let id = connected(&desk.for_ms(200))[0].id;
    pad(i, |p| p.told.clear());
    desk.reader.feel(id, Feel::Light(10, 20, 30));
    desk.reader.feel(id, Feel::Buzz);
    desk.for_ms(400);
    let told = pad(i, |p| p.told.clone());
    assert!(told.iter().any(|r| r[3] & 2 != 0 && r[8..11] == [10, 20, 30]), "light: {told:?}");
    let motors: Vec<_> = told.iter().filter(|r| r[3] & 1 != 0).map(|r| (r[6], r[7])).collect();
    assert!(motors[0].0 > 0 && motors[0].1 > 0, "{motors:?}");
    assert_eq!(motors.last(), Some(&(0, 0)), "and it stops");
}

#[test]
fn out_of_reach_and_back_works_as_before() {
    let mut desk = Desk::new();
    let i = plug(Wire::Bluetooth, |p| p.gyro = [0, 160, 0]);
    let id = connected(&desk.for_ms(200))[0].id;
    pad(i, |p| p.quiet = true);
    assert_eq!(lost(&desk.for_ms(800)), [id]);
    pad(i, |p| p.quiet = false);
    let events = desk.for_ms(300);
    assert_eq!(connected(&events).len(), 1);
    assert!(turning(&events).0 > 30);
    let battery = events.iter().any(|e| matches!(e, PadEvent::Battery { percent: 75, .. }));
    assert!(battery, "whoever starts over needs to hear about the battery again");
}

#[test]
fn a_nap_that_forgets_the_long_reports_is_noticed() {
    for as_windows in [false, true] {
        let mut desk = Desk::new();
        let i = plug(Wire::Bluetooth, |p| (p.gyro, p.as_windows) = ([0, 160, 0], as_windows));
        desk.for_ms(200);
        // Switched off and on again so fast that Windows keeps the connection.
        pad(i, |p| p.quiet = true);
        desk.for_ms(400);
        pad(i, |p| (p.quiet, p.long) = (false, false));
        desk.for_ms(100);
        // The first press after it shows that something is missing.
        pad(i, |p| p.buttons[0] = 8 | 0x20);
        let events = desk.for_ms(1_500);
        let late = desk.for_ms(200);
        assert!(turning(&late).0 > 20, "tilting works again: {:?}", connected(&events));
    }
}

#[test]
fn after_sleep_windows_shows_it_as_new() {
    let mut desk = Desk::new();
    let first = plug(Wire::Bluetooth, |_| {});
    let id = connected(&desk.for_ms(200))[0].id;
    unplug(first);
    assert_eq!(lost(&desk.for_ms(200)), [id]);
    let second = plug(Wire::Bluetooth, |p| p.gyro = [0, 160, 0]);
    let events = desk.for_ms(400);
    assert_eq!(connected(&events).len(), 1);
    assert!(turning(&events).0 > 30);
    assert!(pad(second, |p| p.long));
}

#[test]
fn the_cable_takes_over_from_bluetooth_and_gives_it_back() {
    let mut desk = Desk::new();
    plug(Wire::Bluetooth, |p| p.gyro = [0, 160, 0]);
    let wireless = connected(&desk.for_ms(300))[0].id;
    let cable = plug(Wire::Cable, |p| (p.gyro, p.battery) = ([0, 160, 0], 0x17));
    let events = desk.for_ms(400);
    assert_eq!(lost(&events), [wireless], "the same controller is not there twice");
    let [wired] = &connected(&events)[..] else { panic!("{:?}", connected(&events)) };
    assert_eq!(wired.link, Link::Cable);
    let late = desk.for_ms(200);
    assert!(readings(&late).iter().all(|r| r.pad == wired.id));
    assert!((turning(&late).1 - 10.0).abs() < 0.3);
    unplug(cable);
    let events = desk.for_ms(500);
    assert_eq!(lost(&events), [wired.id]);
    assert_eq!(connected(&events)[0].link, Link::Wireless);
    assert!(turning(&desk.for_ms(200)).0 > 20, "tilting works after the change");
}

#[test]
fn a_copy_without_long_reports_still_works_as_a_plain_controller() {
    for no_measurements in [false, true] {
        let mut desk = Desk::new();
        let i = plug(Wire::Bluetooth, |p| {
            (p.stays_short, p.no_measurements, p.as_windows) = (true, no_measurements, no_measurements);
        });
        desk.for_ms(4_000);
        // Nobody touches it, and it stays.
        let quiet = desk.for_ms(1_000);
        assert_eq!((lost(&quiet), connected(&quiet).len()), (vec![], 0));
        pad(i, |p| p.buttons[0] = 8 | 0x20);
        let events = desk.for_ms(1_000);
        assert_eq!((lost(&events), connected(&events).len()), (vec![], 0), "a held button stays held");
        assert!(readings(&events).last().unwrap().buttons.has(Button::Bottom));
    }
}

#[test]
fn a_copy_without_long_reports_is_said_to_have_no_tilt() {
    for as_windows in [false, true] {
        let mut desk = Desk::new();
        plug(Wire::Bluetooth, |p| (p.stays_short, p.as_windows) = (true, as_windows));
        let events = desk.for_ms(4_000);
        let last = connected(&events).pop().unwrap();
        let can = last.abilities;
        assert!(!can.gyro && !can.accelerometer && !can.touchpad, "{can:?}");
        assert!(lost(&events).len() <= 2, "{:?}", lost(&events));
    }
}

#[test]
fn a_battery_that_cant_be_read_is_not_empty() {
    let mut desk = Desk::new();
    plug(Wire::Cable, |p| p.battery = 0x1E);
    let events = desk.for_ms(300);
    assert!(!events.iter().any(|e| matches!(e, PadEvent::Battery { .. })));
}
