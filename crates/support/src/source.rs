//! Where controller readings come from: a real controller or a recording.

use model::{Feel, Link, PadAbilities, PadEvent, PadFamily, PadId, PadInfo, PadRecord};
use reader::{Reader, ReaderError};
use recorder::Entry;
use std::thread;
use std::time::{Duration, Instant};

/// How long to wait before looking again when there is nothing to read.
const PAUSE: Duration = Duration::from_millis(2);

/// The number of the controller that a recording stands in for.
const PLAYED: PadId = PadId(0);

/// A stream of controller news.
pub enum Source {
    /// Real controllers.
    Controllers(Reader),
    /// A recording, played at its own speed.
    Recording(Replay),
    /// Controllers can't be read on this PC. Its clock still runs.
    Nothing(Instant),
}

/// A recording being played.
pub struct Replay {
    readings: std::iter::Peekable<std::vec::IntoIter<PadRecord>>,
    first_us: u64,
    began: Instant,
    connected: bool,
}

impl Source {
    /// Opens the controllers, or the recording if there is one.
    ///
    /// # Errors
    /// If the controller library can't start.
    pub fn open(recording: Option<Vec<Entry>>) -> Result<Self, ReaderError> {
        let Some(entries) = recording else {
            return Reader::open().map(Self::Controllers);
        };
        let readings: Vec<PadRecord> = entries
            .into_iter()
            .filter_map(
                |e| if let Entry::Reading(r) = e { Some(PadRecord { pad: PLAYED, ..r }) } else { None },
            )
            .collect();
        let first_us = readings.first().map_or(0, |r| r.time_us);
        Ok(Self::Recording(Replay {
            readings: readings.into_iter().peekable(),
            first_us,
            began: Instant::now(),
            connected: false,
        }))
    }

    /// Stands in when nothing can be read.
    #[must_use]
    pub fn nothing() -> Self {
        Self::Nothing(Instant::now())
    }

    /// Nobody is touching a controller.
    pub fn rest(&mut self, resting: bool) {
        if let Self::Controllers(reader) = self {
            reader.rest(resting);
        }
    }

    /// Waits a moment for news and adds it to `out`.
    pub fn wait(&mut self, out: &mut Vec<PadEvent>) {
        match self {
            Self::Controllers(reader) => reader.wait(out),
            Self::Recording(replay) => {
                thread::sleep(PAUSE);
                replay.play(out);
            }
            Self::Nothing(_) => thread::sleep(PAUSE),
        }
    }

    /// Lets the person feel or see something on this controller.
    pub fn feel(&mut self, pad: PadId, feel: Feel) {
        match self {
            Self::Controllers(reader) => reader.feel(pad, feel),
            Self::Recording(_) | Self::Nothing(_) => {}
        }
    }

    /// The time that readings are stamped with.
    #[must_use]
    pub fn now_us(&self) -> u64 {
        match self {
            Self::Controllers(reader) => reader.now_us(),
            Self::Recording(replay) => replay.now_us(),
            Self::Nothing(began) => u64::try_from(began.elapsed().as_micros()).unwrap_or(u64::MAX),
        }
    }
}

impl Replay {
    fn now_us(&self) -> u64 {
        self.first_us + u64::try_from(self.began.elapsed().as_micros()).unwrap_or(u64::MAX - self.first_us)
    }

    fn play(&mut self, out: &mut Vec<PadEvent>) {
        if !self.connected {
            self.connected = true;
            out.push(PadEvent::Connected(PadInfo {
                id: PLAYED,
                name: "Recording".into(),
                family: PadFamily::DualShock4,
                abilities: PadAbilities {
                    gyro: true,
                    accelerometer: true,
                    touchpad: true,
                    ..PadAbilities::default()
                },
                link: Link::Unknown,
            }));
        }
        let now_us = self.now_us();
        while let Some(record) = self.readings.next_if(|r| r.time_us <= now_us) {
            out.push(PadEvent::Record(record));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_goes_on_when_no_controller_can_be_read() {
        let mut source = Source::nothing();
        let before = source.now_us();
        source.wait(&mut Vec::new());
        assert!(source.now_us() >= before + 1_000, "or the guard would think that the app hangs");
    }
}
