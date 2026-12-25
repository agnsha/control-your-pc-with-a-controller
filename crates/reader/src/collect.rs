//! Puts single changes from a controller together into whole readings.
//!
//! No controller library here, so all of it can be tested without one.

use model::tuning::reading as tune;
use model::{Button, MotionSample, PadEvent, PadId, PadInfo, PadRecord, Touch, Vec2, Vec3};
use std::collections::BTreeMap;

/// Which side of the pad.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Side {
    Left,
    Right,
}

/// One change reported by a controller.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Change {
    Button(Button, bool),
    StickX(Side, f32),
    StickY(Side, f32),
    Trigger(Side, f32),
    Finger(usize, Option<Vec2>),
    Gyro {
        rate: Vec3,
        sensor_us: u64,
    },
    Accel {
        pull: Vec3,
    },
    /// The controller has said all it had to say for now.
    Finished,
}

#[derive(Debug)]
struct Pad {
    info: PadInfo,
    now: PadRecord,
    /// Something changed since the last reading was passed on.
    unsent: bool,
    /// Turning and pull both arrived, so this reading is complete.
    motion_complete: bool,
    last_heard_us: u64,
    last_sent_us: u64,
    silent: bool,
}

/// Every connected controller and its reading in progress.
#[derive(Debug, Default)]
pub(crate) struct Collector {
    pads: BTreeMap<PadId, Pad>,
}

impl Collector {
    pub(crate) fn connect(&mut self, info: &PadInfo, now_us: u64, out: &mut Vec<PadEvent>) {
        out.push(PadEvent::Connected(info.clone()));
        let pad = Pad {
            now: PadRecord::at_rest(info.id, now_us),
            info: info.clone(),
            unsent: false,
            motion_complete: false,
            last_heard_us: now_us,
            last_sent_us: now_us,
            silent: false,
        };
        self.pads.insert(info.id, pad);
    }

    pub(crate) fn disconnect(&mut self, id: PadId, out: &mut Vec<PadEvent>) {
        if self.pads.remove(&id).is_some_and(|pad| !pad.silent) {
            out.push(PadEvent::Lost(id));
        }
    }

    pub(crate) fn change(&mut self, id: PadId, change: Change, now_us: u64, out: &mut Vec<PadEvent>) {
        let Some(pad) = self.pads.get_mut(&id) else { return };
        pad.last_heard_us = now_us;
        if pad.silent {
            // Back from silence: a new start, with nothing counted as pressed.
            pad.silent = false;
            out.push(PadEvent::Connected(pad.info.clone()));
        }
        // Over Bluetooth several readings can arrive at once. Turning comes
        // at the end of each, so anything after it belongs to the next.
        let next_reading = match change {
            Change::Gyro { .. } => pad.now.motion.is_some(),
            Change::Accel { .. } | Change::Finished => false,
            Change::Button(..)
            | Change::StickX(..)
            | Change::StickY(..)
            | Change::Trigger(..)
            | Change::Finger(..) => pad.motion_complete,
        };
        if next_reading {
            pad.send(out);
        }
        pad.now.time_us = now_us;
        if pad.take_in(change) {
            pad.unsent = true;
        }
        if change == Change::Finished && pad.unsent {
            pad.send(out);
        }
    }

    /// Repeats quiet controllers and notices the ones that went away.
    pub(crate) fn tick(&mut self, now_us: u64, out: &mut Vec<PadEvent>) {
        for pad in self.pads.values_mut().filter(|p| !p.silent) {
            let talks_all_the_time = pad.info.abilities.gyro;
            if talks_all_the_time && now_us.saturating_sub(pad.last_heard_us) > tune::SILENCE_US {
                pad.silent = true;
                out.push(PadEvent::Lost(pad.info.id));
            } else if now_us.saturating_sub(pad.last_sent_us) >= tune::HEARTBEAT_US {
                pad.now.time_us = now_us;
                pad.send(out);
            }
        }
    }
}

impl Pad {
    fn send(&mut self, out: &mut Vec<PadEvent>) {
        out.push(PadEvent::Record(self.now));
        self.last_sent_us = self.now.time_us;
        self.now.motion = None;
        self.unsent = false;
        self.motion_complete = false;
    }

    /// Stores a change. Returns false when it carried no news.
    fn take_in(&mut self, change: Change) -> bool {
        let clean = |v: f32| if v.is_finite() { v } else { 0.0 };
        match change {
            Change::Button(button, down) => self.now.buttons.set(button, down),
            Change::StickX(Side::Left, x) => self.now.left_stick.x = clean(x),
            Change::StickX(Side::Right, x) => self.now.right_stick.x = clean(x),
            Change::StickY(Side::Left, y) => self.now.left_stick.y = clean(y),
            Change::StickY(Side::Right, y) => self.now.right_stick.y = clean(y),
            Change::Trigger(Side::Left, pull) => self.now.left_trigger = clean(pull),
            Change::Trigger(Side::Right, pull) => self.now.right_trigger = clean(pull),
            Change::Finger(finger, at) => {
                if let Some(place) = self.now.touches.get_mut(finger) {
                    *place = at.filter(|at| at.is_finite()).map(|at| Touch { at });
                }
            }
            Change::Gyro { rate, sensor_us } => {
                self.now.motion = Some(MotionSample { gyro: rate, accel: None, sensor_time_us: sensor_us });
            }
            Change::Accel { pull } => {
                let Some(motion) = &mut self.now.motion else { return false };
                motion.accel = Some(pull);
                self.motion_complete = true;
            }
            Change::Finished => return false,
        }
        true
    }
}

#[cfg(test)]
mod tests;
