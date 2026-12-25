//! The recording format.
//!
//! The first line is `pad-recording 1`. Lines starting with `#` are notes.
//! Every other line is one reading: time, buttons, both sticks, both
//! triggers, then turning, pull and sensor time, then two fingers. A `-`
//! stands for each group that is missing.

use model::{ButtonSet, MotionSample, PadId, PadRecord, Touch, Vec2, Vec3};
use std::fmt::Write;

pub(crate) const FIRST_LINE: &str = "pad-recording 1";

/// One line of a recording.
#[derive(Clone, Debug, PartialEq)]
pub enum Entry {
    /// What the controller reported.
    Reading(PadRecord),
    /// What the test was doing, such as the phrase number.
    Note(String),
}

/// A recording that could not be read, and the line that is wrong.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BadRecording {
    /// Counted from 1.
    pub line: usize,
}

impl std::fmt::Display for BadRecording {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "line {} of the recording can't be read", self.line)
    }
}
impl std::error::Error for BadRecording {}

pub(crate) fn write_line(entry: &Entry, into: &mut String) {
    let done = match entry {
        Entry::Note(note) => writeln!(into, "# {}", note.replace(['\n', '\r'], " ")),
        Entry::Reading(record) => write_reading(record, into),
    };
    // Writing to a string cannot fail.
    debug_assert!(done.is_ok());
}

fn write_reading(r: &PadRecord, into: &mut String) -> std::fmt::Result {
    write!(into, "{} {:x}", r.time_us, r.buttons.bits())?;
    for value in
        [r.left_stick.x, r.left_stick.y, r.right_stick.x, r.right_stick.y, r.left_trigger, r.right_trigger]
    {
        write!(into, " {value}")?;
    }
    match r.motion {
        Some(m) => {
            write!(into, " {} {} {} {}", m.sensor_time_us, m.gyro.x, m.gyro.y, m.gyro.z)?;
            match m.accel {
                Some(a) => write!(into, " {} {} {}", a.x, a.y, a.z)?,
                None => write!(into, " -")?,
            }
        }
        None => write!(into, " -")?,
    }
    for touch in r.touches {
        match touch {
            Some(t) => write!(into, " {} {}", t.at.x, t.at.y)?,
            None => write!(into, " -")?,
        }
    }
    writeln!(into)
}

/// Writes a whole recording at once.
#[must_use]
pub fn write(entries: &[Entry]) -> String {
    let mut text = format!("{FIRST_LINE}\n");
    for entry in entries {
        write_line(entry, &mut text);
    }
    text
}

/// Reads a whole recording.
///
/// # Errors
/// If any line is damaged. Nothing is guessed or skipped.
pub fn read(text: &str) -> Result<Vec<Entry>, BadRecording> {
    let mut lines = text.lines().enumerate().map(|(i, line)| (i + 1, line));
    if lines.next().map(|(_, line)| line) != Some(FIRST_LINE) {
        return Err(BadRecording { line: 1 });
    }
    lines
        .map(|(number, line)| {
            if let Some(note) = line.strip_prefix('#') {
                return Ok(Entry::Note(note.trim().to_owned()));
            }
            read_reading(line).map(Entry::Reading).ok_or(BadRecording { line: number })
        })
        .collect()
}

struct Fields<'a>(std::iter::Peekable<std::str::SplitWhitespace<'a>>);

impl Fields<'_> {
    fn number(&mut self) -> Option<f32> {
        self.0.next()?.parse().ok().filter(|v: &f32| v.is_finite())
    }

    fn missing(&mut self) -> bool {
        self.0.next_if_eq(&"-").is_some()
    }

    fn pair(&mut self) -> Option<Vec2> {
        Some(Vec2::new(self.number()?, self.number()?))
    }

    fn triple(&mut self) -> Option<Vec3> {
        Some(Vec3::new(self.number()?, self.number()?, self.number()?))
    }

    fn touch(&mut self) -> Option<Option<Touch>> {
        if self.missing() { Some(None) } else { Some(Some(Touch { at: self.pair()? })) }
    }
}

fn read_reading(line: &str) -> Option<PadRecord> {
    let mut fields = Fields(line.split_whitespace().peekable());
    let time_us = fields.0.next()?.parse().ok()?;
    let buttons = ButtonSet::from_bits(u32::from_str_radix(fields.0.next()?, 16).ok()?);
    let (left_stick, right_stick) = (fields.pair()?, fields.pair()?);
    let (left_trigger, right_trigger) = (fields.number()?, fields.number()?);
    let motion = if fields.missing() {
        None
    } else {
        let sensor_time_us = fields.0.next()?.parse().ok()?;
        let gyro = fields.triple()?;
        let accel = if fields.missing() { None } else { Some(fields.triple()?) };
        Some(MotionSample { gyro, accel, sensor_time_us })
    };
    let touches = [fields.touch()?, fields.touch()?];
    fields.0.next().is_none().then_some(PadRecord {
        pad: PadId(0),
        time_us,
        buttons,
        left_stick,
        right_stick,
        left_trigger,
        right_trigger,
        motion,
        touches,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use model::Button;

    fn full_reading() -> PadRecord {
        PadRecord {
            buttons: ButtonSet::EMPTY.with(Button::Top).with(Button::Mute),
            left_stick: Vec2::new(-0.1, 0.333_333_34),
            right_trigger: 0.5,
            motion: Some(MotionSample {
                gyro: Vec3::new(-12.5, 0.1, 3e-7),
                accel: Some(Vec3::new(0.0, 0.98, -0.2)),
                sensor_time_us: 77,
            }),
            touches: [None, Some(Touch { at: Vec2::new(0.25, 0.75) })],
            ..PadRecord::at_rest(PadId(0), 123_456)
        }
    }

    #[test]
    fn what_is_written_reads_back_exactly() {
        let mut no_accel = full_reading();
        no_accel.motion = no_accel.motion.map(|m| MotionSample { accel: None, ..m });
        let entries = [
            Entry::Note("way=GyroSwipe phrase=12".into()),
            Entry::Reading(full_reading()),
            Entry::Reading(no_accel),
            Entry::Reading(PadRecord::at_rest(PadId(0), 9)),
        ];
        assert_eq!(read(&write(&entries)).unwrap(), entries);
    }

    #[test]
    fn a_damaged_line_is_named() {
        let mut good = String::new();
        write_line(&Entry::Reading(full_reading()), &mut good);
        let cut_short = &good[..good.len() - 8];
        for bad in ["hello", cut_short, "1 0 NaN 0 0 0 0 0 - - -", "1 0 0 0 0 0 0 0 - - - 5"] {
            let text = format!("{FIRST_LINE}\n{good}{bad}\n");
            assert_eq!(read(&text), Err(BadRecording { line: 3 }), "{bad}");
        }
        assert_eq!(read(""), Err(BadRecording { line: 1 }));
        assert_eq!(read("pad-recording 2\n"), Err(BadRecording { line: 1 }));
    }

    #[test]
    fn a_note_can_not_break_into_other_lines() {
        let mut text = String::new();
        write_line(&Entry::Note("a\n1 0 - fake".into()), &mut text);
        assert_eq!(text.lines().count(), 1);
    }
}
