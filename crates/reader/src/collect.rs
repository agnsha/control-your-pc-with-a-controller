//! Puts single changes from a controller together into whole readings.
//!
//! No controller library here, so all of it can be tested without one.

use model::tuning::reading as tune;
use model::{Button, Link, MotionSample, PadEvent, PadId, PadInfo, PadRecord, Touch, Vec2, Vec3};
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

/// Whether the app knows about a pad.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Stage {
    /// It says it has motion sensors, and that is being checked: a DualShock 4
    /// on Bluetooth keeps them to itself until it is asked, and copies of it
    /// may have none.
    Checking { since_us: u64, tries: u32 },
    /// In use.
    Known,
    /// It normally talks all the time, and has stopped.
    Silent,
}

#[derive(Debug)]
struct Pad {
    info: PadInfo,
    now: PadRecord,
    stage: Stage,
    /// Told again to whoever starts over.
    battery: Option<(u8, bool)>,
    /// The last time its motion sensors showed that they work.
    felt_us: u64,
    /// Something changed since the last reading was passed on.
    unsent: bool,
    /// Turning and pull both arrived, so this reading is complete.
    motion_complete: bool,
    last_heard_us: u64,
    last_sent_us: u64,
}

/// Every connected controller and its reading in progress.
#[derive(Debug, Default)]
pub(crate) struct Collector {
    pads: BTreeMap<PadId, Pad>,
}

impl Collector {
    pub(crate) fn connect(&mut self, info: &PadInfo, now_us: u64, out: &mut Vec<PadEvent>) {
        let checking = Stage::Checking { since_us: now_us, tries: 1 };
        let mut pad = Pad {
            now: PadRecord::at_rest(info.id, now_us),
            info: info.clone(),
            stage: checking,
            battery: None,
            felt_us: now_us,
            unsent: false,
            motion_complete: false,
            last_heard_us: now_us,
            last_sent_us: now_us,
        };
        if !info.abilities.gyro {
            pad.introduce(out);
        }
        self.pads.insert(info.id, pad);
    }

    pub(crate) fn disconnect(&mut self, id: PadId, out: &mut Vec<PadEvent>) {
        if self.pads.remove(&id).is_some_and(|pad| pad.stage == Stage::Known) {
            out.push(PadEvent::Lost(id));
        }
    }

    pub(crate) fn battery(&mut self, id: PadId, percent: u8, charging: bool, out: &mut Vec<PadEvent>) {
        let Some(pad) = self.pads.get_mut(&id) else { return };
        pad.battery = Some((percent, charging));
        if pad.stage == Stage::Known {
            out.push(PadEvent::Battery { pad: id, percent, charging });
        }
    }

    pub(crate) fn change(&mut self, id: PadId, change: Change, now_us: u64, out: &mut Vec<PadEvent>) {
        let Some(pad) = self.pads.get_mut(&id) else { return };
        pad.last_heard_us = now_us;
        if pad.stage != Stage::Known {
            pad.now.time_us = now_us;
            pad.take_in(change);
            pad.feel_for_life(change, now_us);
            pad.check(change, now_us, out);
            return;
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
        pad.feel_for_life(change, now_us);
        if change == Change::Finished && pad.unsent {
            pad.send(out);
        }
    }

    /// Repeats quiet controllers and notices the ones that went away. Answers
    /// with those that have to be opened again to ask for their sensors.
    pub(crate) fn tick(&mut self, now_us: u64, out: &mut Vec<PadEvent>) -> Vec<PadId> {
        let mut again = Vec::new();
        for pad in self.pads.values_mut() {
            match pad.stage {
                Stage::Silent => {}
                Stage::Checking { since_us, tries } => {
                    if now_us.saturating_sub(since_us) < tune::CHECK_US {
                    } else if tries < tune::CHECKS {
                        pad.stage = Stage::Checking { since_us: now_us, tries: tries + 1 };
                        again.push(pad.info.id);
                    } else {
                        pad.do_without(out);
                    }
                }
                Stage::Known => {
                    let talks_all_the_time = pad.info.abilities.gyro;
                    if talks_all_the_time && now_us.saturating_sub(pad.last_heard_us) > tune::SILENCE_US {
                        pad.stage = Stage::Silent;
                        out.push(PadEvent::Lost(pad.info.id));
                    } else if talks_all_the_time && now_us.saturating_sub(pad.felt_us) > tune::CHECK_US {
                        // It still talks, but no longer about motion, as after
                        // it was switched off and on in the blink of an eye.
                        pad.stage = Stage::Checking { since_us: 0, tries: 1 };
                        out.push(PadEvent::Lost(pad.info.id));
                    } else if now_us.saturating_sub(pad.last_sent_us) >= tune::HEARTBEAT_US {
                        pad.now.time_us = now_us;
                        pad.send(out);
                    }
                }
            }
        }
        again
    }

    /// Opening a pad takes time that is not its fault.
    pub(crate) fn opened_again(&mut self, id: PadId, at_us: u64) {
        if let Some(Pad { stage: Stage::Checking { since_us, .. }, .. }) = self.pads.get_mut(&id) {
            *since_us = at_us;
        }
    }
}

impl Pad {
    /// Tells the app about it. Whatever is held down now counts as held
    /// since before.
    fn introduce(&mut self, out: &mut Vec<PadEvent>) {
        self.stage = Stage::Known;
        self.now.motion = None;
        (self.unsent, self.motion_complete) = (false, false);
        out.push(PadEvent::Connected(self.info.clone()));
        if let Some((percent, charging)) = self.battery {
            out.push(PadEvent::Battery { pad: self.info.id, percent, charging });
        }
    }

    /// Working sensors always feel the pull of the earth. Reports that hold no
    /// motion are read as no turning and no pull at all.
    fn feel_for_life(&mut self, change: Change, now_us: u64) {
        let alive = if let Change::Accel { pull } = change {
            pull.length() > tune::NO_PULL
        } else {
            // A few pads have nothing but the gyro.
            matches!(change, Change::Gyro { .. }) && !self.info.abilities.accelerometer
        };
        if alive {
            self.felt_us = now_us;
        }
    }

    /// Looks for the first sign that the sensors work.
    fn check(&mut self, change: Change, now_us: u64, out: &mut Vec<PadEvent>) {
        if self.felt_us == now_us && matches!(change, Change::Accel { .. } | Change::Finished) {
            self.introduce(out);
        } else if self.stage == Stage::Silent && !matches!(change, Change::Gyro { .. }) {
            // Heard again, though maybe without its sensors.
            self.stage = Stage::Checking { since_us: now_us, tries: 1 };
        }
    }

    /// It has no working motion sensors after all, so it is used like a pad
    /// that never had any.
    fn do_without(&mut self, out: &mut Vec<PadEvent>) {
        // Only the long reports tell about the battery, and only they hold
        // the touchpad.
        let short = self.info.link != Link::Cable && self.battery.is_none();
        let can = &mut self.info.abilities;
        (can.gyro, can.accelerometer) = (false, false);
        can.touchpad &= !short;
        let line = if short {
            "This controller sends no tilt or touchpad over Bluetooth. With a cable it may. \
             You can type with the sticks."
        } else {
            "This controller sends no tilt. You can type with the sticks."
        };
        self.introduce(out);
        out.push(PadEvent::Trouble(line.to_owned()));
    }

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
