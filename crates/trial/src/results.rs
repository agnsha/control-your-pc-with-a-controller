//! The results file: one line for each finished round, readable in Excel.
//!
//! It holds numbers only, never what was typed.

use crate::Tally;
use crate::order::{WAYS, code, from_code};
use brain::Method;
use model::tuning::trial as tune;

const FIRST_LINE: &str = "date,person,day,way,words a minute,wrong in 100,fixed in 100,phrases,seconds,tiredness 1 to 5,controller";

/// The way every other way is measured against.
const YARDSTICK: Method = Method::KeyByKey;

/// One finished round.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    /// As year-month-day.
    pub date: String,
    /// People are numbered, not named.
    pub person: u32,
    /// The how-manieth day of this person, from 1.
    pub day: u32,
    /// How they typed.
    pub way: Method,
    /// Speed.
    pub words_per_minute: f32,
    /// Letters in 100 left wrong.
    pub left_wrong: f32,
    /// Letters in 100 erased again.
    pub fixed: f32,
    /// Phrases copied.
    pub phrases: usize,
    /// Seconds of typing.
    pub seconds: f32,
    /// How tired the wrist feels, if they said.
    pub tiredness: Option<u8>,
    /// The controller's name.
    pub controller: String,
}

impl Row {
    /// Fills in the numbers of a round.
    #[must_use]
    pub fn new(date: &str, person: u32, day: u32, way: Method, round: &Tally, controller: &str) -> Self {
        Self {
            date: date.to_owned(),
            person,
            day,
            way,
            words_per_minute: round.words_per_minute(),
            left_wrong: round.left_wrong(),
            fixed: round.fixed(),
            phrases: round.phrases,
            seconds: round.seconds as f32,
            tiredness: None,
            controller: controller.to_owned(),
        }
    }
}

/// A results file that could not be read, and the line that is wrong.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BadResults {
    /// Counted from 1.
    pub line: usize,
}

impl std::fmt::Display for BadResults {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "line {} of the results file can't be read", self.line)
    }
}
impl std::error::Error for BadResults {}

/// One line for the file, with the heading first when the file is new.
#[must_use]
pub fn write_row(row: &Row, file_is_new: bool) -> String {
    // A comma or quote in a controller's name would break the columns.
    let controller: String = row
        .controller
        .chars()
        .map(|c| if c == ',' || c == '"' || c.is_control() { ' ' } else { c })
        .collect();
    let heading = if file_is_new { format!("{FIRST_LINE}\r\n") } else { String::new() };
    format!(
        "{heading}{},{},{},{},{:.1},{:.1},{:.1},{},{:.0},{},{controller}\r\n",
        row.date,
        row.person,
        row.day,
        code(row.way),
        row.words_per_minute,
        row.left_wrong,
        row.fixed,
        row.phrases,
        row.seconds,
        row.tiredness.map_or_else(String::new, |t| t.to_string()),
    )
}

/// Reads the whole file.
///
/// # Errors
/// If a line is damaged.
pub fn read_rows(text: &str) -> Result<Vec<Row>, BadResults> {
    text.lines()
        .enumerate()
        .skip(1)
        .filter(|(_, line)| !line.trim().is_empty())
        .map(|(i, line)| read_row(line).ok_or(BadResults { line: i + 1 }))
        .collect()
}

fn read_row(line: &str) -> Option<Row> {
    let mut cells = line.splitn(11, ',');
    Some(Row {
        date: cells.next()?.to_owned(),
        person: cells.next()?.parse().ok()?,
        day: cells.next()?.parse().ok()?,
        way: from_code(cells.next()?)?,
        words_per_minute: cells.next()?.parse().ok()?,
        left_wrong: cells.next()?.parse().ok()?,
        fixed: cells.next()?.parse().ok()?,
        phrases: cells.next()?.parse().ok()?,
        seconds: cells.next()?.parse().ok()?,
        tiredness: match cells.next()? {
            "" => None,
            cell => Some(cell.parse().ok()?),
        },
        controller: cells.next()?.trim_end().to_owned(),
    })
}

/// Which day of the test it is for this person.
#[must_use]
pub fn day_for(rows: &[Row], person: u32, today: &str) -> u32 {
    let mine = || rows.iter().filter(|r| r.person == person);
    if let Some(row) = mine().find(|r| r.date == today) {
        return row.day;
    }
    mine().map(|r| r.day).max().unwrap_or(0) + 1
}

/// How one way did for one person on the latest day it was tried.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Standing {
    /// How they typed.
    pub way: Method,
    /// The day the numbers are from.
    pub day: u32,
    /// Speed that day, over all rounds.
    pub words_per_minute: f32,
    /// Letters in 100 left wrong that day.
    pub left_wrong: f32,
    /// Speed on the first day it was tried.
    pub first_day_speed: f32,
}

/// Each way this person has tried, fastest first.
#[must_use]
pub fn standings(rows: &[Row], person: u32) -> Vec<Standing> {
    let mut found: Vec<Standing> = WAYS
        .into_iter()
        .filter_map(|way| {
            let mine: Vec<&Row> = rows.iter().filter(|r| r.person == person && r.way == way).collect();
            let latest = mine.iter().map(|r| r.day).max()?;
            let first = mine.iter().map(|r| r.day).min()?;
            let on = |day: u32, number: fn(&Row) -> f32| {
                let day_rows: Vec<&&Row> = mine.iter().filter(|r| r.day == day).collect();
                let time: f32 = day_rows.iter().map(|r| r.seconds.max(1.0)).sum();
                day_rows.iter().map(|r| number(r) * r.seconds.max(1.0)).sum::<f32>() / time
            };
            Some(Standing {
                way,
                day: latest,
                words_per_minute: on(latest, |r| r.words_per_minute),
                left_wrong: on(latest, |r| r.left_wrong),
                first_day_speed: on(first, |r| r.words_per_minute),
            })
        })
        .collect();
    found.sort_by(|a, b| b.words_per_minute.total_cmp(&a.words_per_minute));
    found
}

/// What the numbers say against the plan's pass mark.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Verdict {
    /// Not enough days, or no round with the yardstick yet.
    TooEarly {
        /// Days still to go.
        days_left: u32,
        /// The yardstick has not been measured.
        needs_yardstick: bool,
    },
    /// This way is good enough to build the app on.
    Passed(Method),
    /// Nothing was good enough; this came closest.
    Failed(Method),
}

/// Judges one person's results.
#[must_use]
pub fn verdict(standings: &[Standing]) -> Verdict {
    let yardstick = standings.iter().find(|s| s.way == YARDSTICK);
    let last_day = standings.iter().map(|s| s.day).max().unwrap_or(0);
    let ours = || standings.iter().filter(|s| s.way != YARDSTICK);
    let (Some(yardstick), Some(best), true) = (yardstick, ours().next(), last_day >= tune::DAYS) else {
        return Verdict::TooEarly {
            days_left: tune::DAYS.saturating_sub(last_day),
            needs_yardstick: yardstick.is_none(),
        };
    };
    let passes = |s: &&Standing| {
        s.words_per_minute >= tune::PASS_SPEED
            && s.left_wrong <= tune::PASS_WRONG
            && s.words_per_minute >= tune::PASS_AGAINST_HOPPING * yardstick.words_per_minute
    };
    ours().find(passes).map_or(Verdict::Failed(best.way), |s| Verdict::Passed(s.way))
}

#[cfg(test)]
mod tests {
    use super::*;
    const SWIPE: Method = Method::GyroSwipe;
    const STICKS: Method = Method::TwoSticks;

    fn row(day: u32, way: Method, speed: f32, wrong: f32) -> Row {
        Row {
            date: format!("2026-12-{:02}", 24 + day),
            person: 1,
            day,
            way,
            words_per_minute: speed,
            left_wrong: wrong,
            fixed: 3.0,
            phrases: 8,
            seconds: 100.0,
            tiredness: Some(2),
            controller: "DualShock 4".into(),
        }
    }

    #[test]
    fn rows_read_back_as_they_were_written() {
        let mut unrated = row(2, STICKS, 9.0, 0.0);
        unrated.tiredness = None;
        let rows = [row(1, SWIPE, 14.5, 1.5), unrated];
        let file = format!("{}{}", write_row(&rows[0], true), write_row(&rows[1], false));
        assert_eq!(read_rows(&file).unwrap(), rows);
    }

    #[test]
    fn a_strange_controller_name_can_not_break_the_columns() {
        let mut odd = row(1, SWIPE, 1.0, 1.0);
        odd.controller = "Pad, \"Pro\"\n=1".into();
        let file = write_row(&odd, true);
        assert_eq!(file.lines().count(), 2);
        assert_eq!(read_rows(&file).unwrap().len(), 1);
    }

    #[test]
    fn a_damaged_line_is_named() {
        let file = write_row(&row(1, SWIPE, 1.0, 1.0), true) + "oops\r\n";
        assert_eq!(read_rows(&file), Err(BadResults { line: 3 }));
        assert_eq!(read_rows(""), Ok(vec![]));
    }

    #[test]
    fn days_count_only_days_that_were_used() {
        let rows = [row(1, SWIPE, 1.0, 1.0), row(2, SWIPE, 1.0, 1.0)];
        assert_eq!(day_for(&rows, 1, "2026-12-26"), 2, "the same day again");
        assert_eq!(day_for(&rows, 1, "2027-02-01"), 3, "after a long break");
        assert_eq!(day_for(&rows, 2, "2026-12-26"), 1, "someone new");
    }

    #[test]
    fn standings_use_the_latest_day_and_remember_the_first() {
        let rows = [row(1, SWIPE, 10.0, 5.0), row(1, STICKS, 12.0, 1.0), row(3, SWIPE, 20.0, 1.0)];
        let found = standings(&rows, 1);
        assert_eq!(found.len(), 2);
        assert_eq!((found[0].way, found[0].words_per_minute, found[0].first_day_speed), (SWIPE, 20.0, 10.0));
        assert!(standings(&rows, 9).is_empty());
    }

    fn judged(swipe: (f32, f32), hopping: f32, day: u32) -> Verdict {
        let rows = [row(day, SWIPE, swipe.0, swipe.1), row(day, YARDSTICK, hopping, 0.0)];
        verdict(&standings(&rows, 1))
    }

    #[test]
    fn the_pass_mark_is_the_one_in_the_plan() {
        assert_eq!(judged((20.0, 2.0), 13.0, 5), Verdict::Passed(SWIPE));
        assert_eq!(judged((19.9, 0.0), 5.0, 5), Verdict::Failed(SWIPE), "too slow");
        assert_eq!(judged((30.0, 2.1), 5.0, 5), Verdict::Failed(SWIPE), "too many mistakes");
        assert_eq!(judged((21.0, 0.0), 14.1, 5), Verdict::Failed(SWIPE), "hardly beats hopping");
    }

    #[test]
    fn a_verdict_waits_for_five_days_and_the_yardstick() {
        assert_eq!(judged((40.0, 0.0), 5.0, 3), Verdict::TooEarly { days_left: 2, needs_yardstick: false });
        let alone = [row(5, SWIPE, 40.0, 0.0)];
        assert_eq!(verdict(&standings(&alone, 1)), Verdict::TooEarly { days_left: 0, needs_yardstick: true });
        assert_eq!(verdict(&[]), Verdict::TooEarly { days_left: 5, needs_yardstick: true });
    }
}
