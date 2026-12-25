//! What the app has learned about the person: how far and which way their
//! flicks go, and what they usually click in each program.
//!
//! Everything here is numbers. Programs and things on the screen are known by
//! marks made from a file name or from sizes and places, never by their words.

use crate::Desk;
use model::tuning::{habits as tune, lock_on};
use model::{Area, Target, Vec2};
use std::collections::BTreeMap;

/// A flick on the way to something.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Start {
    pub(crate) from: Vec2,
    /// Which way the stick went, before any correction.
    pub(crate) toward: Vec2,
    /// Pixels the push asked for, before any correction.
    pub(crate) wanted: f32,
    /// From 0, the lightest push, to 1.
    pub(crate) share: f32,
}

/// What is known about one program.
#[derive(Clone, Debug, Default, PartialEq)]
struct Program {
    /// How often each thing was clicked. Older clicks count less and less, so
    /// that a new habit takes over within a few dozen clicks.
    often: BTreeMap<u64, f32>,
    /// How often one was clicked right after the other. Nothing before it, as
    /// right after another program, is a zero.
    next: BTreeMap<(u64, u64), f32>,
    /// How often a flick went there and was not meant to.
    not: BTreeMap<u64, f32>,
    /// How often a part of the screen was clicked, whatever was there. Pages
    /// change, but links stay where links usually are.
    parts: BTreeMap<u8, f32>,
}

/// Learned from clicks, and kept in a small file.
#[derive(Clone, Debug, PartialEq)]
pub struct Habits {
    /// How much further than usual this person's pushes should go, as a power
    /// of e, and how much more that is for a hard push than for a light one.
    gain: f32,
    span: f32,
    /// Radians that flicks to the right, down, left and up are turned.
    turns: [f32; 4],
    /// How far off this hand is: radians, and the distance as a power of e.
    off: Vec2,
    /// Flicks that this was learned from.
    flicks: f32,
    /// Stick travel a second of this person's fast pushes, as a power of e
    /// times the usual one.
    fast: f32,
    programs: BTreeMap<u64, Program>,
    /// The program and thing clicked last.
    last: Option<(u64, u64)>,
    /// How the last days went: flicks, and those that were right at once.
    days: Vec<Day>,
    /// Days since 1970.
    today: u32,
}

/// One day of flicks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Day {
    /// Days since 1970, so that it needs no calendar.
    pub day: u32,
    /// Things that a flick was made for.
    pub meant: u32,
    /// Those that the first flick reached.
    pub first: u32,
}

impl Default for Habits {
    fn default() -> Self {
        Self {
            gain: 0.0,
            span: 0.0,
            turns: [0.0; 4],
            off: Vec2::new(lock_on::ANGLE_SPREAD, lock_on::REACH_SPREAD),
            flicks: 0.0,
            fast: 0.0,
            programs: BTreeMap::new(),
            last: None,
            days: Vec::new(),
            today: 0,
        }
    }
}

/// One of the parts of the screen that `parts` counts in.
fn part_of(area: Area, screen: Area) -> u8 {
    let (at, size) = (area.middle() - screen.min, screen.size());
    let step = |v: f32, whole: f32, parts: f32| (v / whole.max(1.0) * parts).clamp(0.0, parts - 1.0) as u8;
    step(at.y, size.y, 9.0) * 16 + step(at.x, size.x, 16.0)
}

/// Which quarter a direction is in: right, down, left, up.
fn quarter(toward: Vec2) -> usize {
    match (toward.x.abs() >= toward.y.abs(), toward.x >= 0.0, toward.y >= 0.0) {
        (true, true, _) => 0,
        (false, _, true) => 1,
        (true, false, _) => 2,
        (false, _, false) => 3,
    }
}

/// Radians from one direction to another, the short way round.
pub(crate) fn turn_between(from: Vec2, to: Vec2) -> f32 {
    (from.x * to.y - from.y * to.x).atan2(from.dot(to))
}

pub(crate) fn turned(v: Vec2, by: f32) -> Vec2 {
    let (sin, cos) = by.sin_cos();
    Vec2::new(v.x * cos - v.y * sin, v.x * sin + v.y * cos)
}

impl Habits {
    /// Factor for the distance that a push of this strength asks for.
    pub(crate) fn stretch(&self, share: f32) -> f32 {
        (self.gain + self.span * (share - 0.5)).exp()
    }

    /// The direction this person most likely meant.
    pub(crate) fn straighten(&self, toward: Vec2) -> Vec2 {
        turned(toward, self.turns.get(quarter(toward)).copied().unwrap_or(0.0))
    }

    /// Stick travel a second of a very fast flick by this person.
    pub(crate) fn swipe_speed(&self) -> f32 {
        let (least, most) = lock_on::SWIPE_SPEEDS;
        (tune::FAST_PUSH * self.fast.exp() * lock_on::SWIPE_TIMES).clamp(least, most)
    }

    /// An ordinary push went all the way to the rim at this speed.
    pub(crate) fn pushed(&mut self, speed: f32) {
        // Steps up are larger than steps down, so this settles where the
        // wanted share of the pushes is slower.
        let faster = speed > tune::FAST_PUSH * self.fast.exp();
        let step = if faster { tune::FAST_SHARE } else { tune::FAST_SHARE - 1.0 };
        self.fast = (self.fast + step * tune::FAST_LEARNS).clamp(-1.0, 1.0);
    }

    /// A push that was taken for a very fast flick was an ordinary one.
    pub(crate) fn not_a_swipe(&mut self, speed: f32) {
        let wanted = (speed * 1.03 / lock_on::SWIPE_TIMES / tune::FAST_PUSH).ln();
        self.fast = self.fast.max(self.fast + (wanted - self.fast) * 0.5).clamp(-1.0, 1.0);
    }

    /// How far off this hand usually is, sideways in radians and along the
    /// way as a power of e.
    pub(crate) const fn off(&self) -> Vec2 {
        self.off
    }

    /// How likely each thing on the screen is what this person wants next,
    /// before the flick is looked at. The answer is the logarithm of a share,
    /// so all of them together are one.
    ///
    /// Four opinions, from the most general to the most special. Each one
    /// starts from the one before and moves away from it as far as there are
    /// clicks to show for it.
    pub(crate) fn likely(&self, desk: &Desk<'_>) -> Vec<f32> {
        let targets = desk.targets;
        let usual = |t: &Target| (t.likely.clamp(-tune::USUAL_MOST, tune::USUAL_MOST) * tune::USUAL).exp();
        let mut share: Vec<f32> = targets.iter().map(usual).collect();
        let whole: f32 = share.iter().sum();
        share.iter_mut().for_each(|p| *p /= whole.max(f32::MIN_POSITIVE));
        if let Some(known) = self.programs.get(&desk.program) {
            let mut crowd = [0.0_f32; 256];
            let parts: Vec<u8> = targets.iter().map(|t| part_of(t.area, desk.screen)).collect();
            for part in &parts {
                crowd[usize::from(*part)] += 1.0;
            }
            let last = self.last.filter(|(p, _)| *p == desk.program).map_or(0, |(_, last)| last);
            let count = |all: &BTreeMap<u64, f32>, t: &Target| all.get(&t.mark).copied().unwrap_or(0.0);
            blend(&mut share, tune::PARTS_NEED, |i| {
                let part = parts.get(i).copied().unwrap_or(0);
                known.parts.get(&part).copied().unwrap_or(0.0) / crowd[usize::from(part)].max(1.0)
            });
            blend(&mut share, tune::OFTEN_NEEDS, |i| targets.get(i).map_or(0.0, |t| count(&known.often, t)));
            blend(&mut share, tune::NEXT_NEEDS, |i| {
                targets.get(i).and_then(|t| known.next.get(&(last, t.mark))).copied().unwrap_or(0.0)
            });
            for (share, target) in share.iter_mut().zip(targets) {
                *share *= (-tune::NOT * count(&known.not, target)).exp();
            }
        }
        share.into_iter().map(|p| p.max(1e-9).ln()).collect()
    }

    /// Something was clicked.
    pub(crate) fn clicked(&mut self, program: u64, target: &Target, screen: Area) {
        if !self.programs.contains_key(&program) && self.programs.len() >= tune::PROGRAMS {
            // The one with the fewest clicks goes.
            let clicks = |known: &Program| known.often.values().sum::<f32>();
            let least = self.programs.iter().min_by(|a, b| clicks(a.1).total_cmp(&clicks(b.1)));
            if let Some(least) = least.map(|(name, _)| *name) {
                self.programs.remove(&least);
            }
        }
        let last = self.last.filter(|(p, _)| *p == program).map_or(0, |(_, last)| last);
        let known = self.programs.entry(program).or_default();
        known.often.values_mut().for_each(|t| *t *= tune::FADES);
        known.parts.values_mut().for_each(|t| *t *= tune::FADES);
        // Only what is known about this very place fades here.
        let row = (last, 0)..=(last, u64::MAX);
        known.next.range_mut(row).for_each(|(_, t)| *t *= tune::NEXT_FADES);
        *known.often.entry(target.mark).or_default() += 1.0;
        *known.parts.entry(part_of(target.area, screen)).or_default() += 1.0;
        known.not.values_mut().for_each(|t| *t *= tune::FADES);
        known.not.remove(&target.mark);
        if last != target.mark {
            *known.next.entry((last, target.mark)).or_default() += 1.0;
        }
        forget_the_least(&mut known.often);
        forget_the_least(&mut known.next);
        self.last = Some((program, target.mark));
    }

    /// A flick landed on something that was not meant.
    pub(crate) fn not_this(&mut self, program: u64, mark: u64) {
        let known = self.programs.entry(program).or_default();
        let not = known.not.entry(mark).or_default();
        *not = (*not + 1.0).min(tune::NOT_MOST);
        forget_the_least(&mut known.not);
    }

    /// Something was reached with this many flicks.
    pub(crate) fn reached(&mut self, flicks: u32) {
        let day = self.today;
        if self.days.last().is_none_or(|last| last.day != day) {
            self.days.push(Day { day, ..Day::default() });
            let old = self.days.len().saturating_sub(tune::DAYS);
            self.days.drain(..old);
        }
        if let Some(today) = self.days.last_mut() {
            today.meant += 1;
            today.first += u32::from(flicks == 1);
        }
    }

    /// Tells which day it is, for [`Self::days`].
    pub(crate) const fn set_day(&mut self, day: u32) {
        self.today = day;
    }

    pub(crate) const fn today(&self) -> u32 {
        self.today
    }

    /// How the last days went, the oldest first.
    #[must_use]
    pub fn days(&self) -> &[Day] {
        &self.days
    }

    /// How well the person is known, from 0 to 1: how much of the guessing
    /// rests on their own clicks.
    #[must_use]
    pub fn known(&self) -> f32 {
        let clicks: f32 = self.programs.values().flat_map(|p| p.often.values()).sum();
        clicks / (clicks + tune::KNOWN_AT)
    }

    /// A click shows where a flick should have gone. `sure`, from 0 to 1, says
    /// how likely it was meant for that.
    pub(crate) fn learn(&mut self, start: Start, clicked: Vec2, sure: f32) {
        let way = clicked - start.from;
        let turn = turn_between(start.toward, way);
        let far = way.length();
        if far < start.wanted * 0.2 || far > start.wanted * 5.0 || turn.abs() > tune::TURN_COUNTS {
            return;
        }
        // The first ones say the most, because nothing is known yet.
        self.flicks = (self.flicks + sure).min(1_000.0);
        let share = (1.0 / (self.flicks + tune::LEARNS_FIRST)).max(tune::LEARNS) * sure;
        let off = (far / start.wanted / self.stretch(start.share)).ln();
        self.gain = (self.gain + share * off).clamp(-tune::GAIN_MOST, tune::GAIN_MOST);
        // Half of the strengths lie within a quarter of the middle, so four
        // times the change moves this about as fast.
        let span = self.span + share * 4.0 * off * (start.share - 0.5);
        self.span = span.clamp(-tune::SPAN_MOST, tune::SPAN_MOST);
        if let Some(known) = self.turns.get_mut(quarter(start.toward)) {
            let still = turn - *known;
            *known = (*known + share * still).clamp(-tune::TURN_MOST, tune::TURN_MOST);
            // What the corrections did not explain is how shaky the hand is.
            let spread = |now: f32, miss: f32, usual: f32| {
                let miss = miss.abs().min(usual * 3.0);
                let now = now * now + tune::SPREAD_LEARNS * sure * (miss * miss - now * now);
                now.sqrt().clamp(usual * tune::SPREADS.0, usual * tune::SPREADS.1)
            };
            self.off = Vec2::new(
                spread(self.off.x, still, lock_on::ANGLE_SPREAD),
                spread(self.off.y, off, lock_on::REACH_SPREAD),
            );
        }
    }

    /// Is there anything to forget?
    #[must_use]
    pub fn is_empty(&self) -> bool {
        *self == Self { last: self.last, today: self.today, ..Self::default() }
    }

    /// Writes the file.
    #[must_use]
    pub fn to_text(&self) -> String {
        let turns: String = self.turns.iter().map(|turn| format!(" {turn:.3}")).collect();
        let mut lines = vec![
            "habits 2".to_owned(),
            format!(
                "pushes {:.3} {:.3}{turns} {:.3} {:.3} {:.3} {:.1}",
                self.gain, self.span, self.fast, self.off.x, self.off.y, self.flicks
            ),
        ];
        lines.extend(self.days.iter().map(|d| format!("day {} {} {}", d.day, d.meant, d.first)));
        for (program, known) in &self.programs {
            lines.push(format!("program {program:x}"));
            let list = |name: &'static str, all: &BTreeMap<u64, f32>| -> Vec<String> {
                all.iter().map(|(mark, times)| format!("{name} {mark:x} {times:.2}")).collect()
            };
            lines.extend(list("often", &known.often));
            lines.extend(list("not", &known.not));
            lines.extend(known.parts.iter().map(|(part, times)| format!("part {part:x} {times:.2}")));
            let next = known.next.iter();
            lines.extend(next.map(|((from, to), times)| format!("next {from:x} {to:x} {times:.2}")));
        }
        lines.push(String::new());
        lines.join("\n")
    }

    /// Reads the file, also that of version 0.3. A damaged one gives `None`,
    /// and learning starts over.
    #[must_use]
    pub fn from_text(text: &str) -> Option<Self> {
        let mut lines = text.lines();
        let new = match lines.next()? {
            "habits 2" => true,
            "habits 1" => false,
            _ => return None,
        };
        let mut all = Self::default();
        let mut program = None;
        for line in lines {
            let mut words = line.split(' ');
            let what = words.next()?;
            let mut mark = || u64::from_str_radix(words.next()?, 16).ok();
            if what == "program" {
                let name = mark()?;
                all.programs.insert(name, Program::default());
                program = Some(name);
                continue;
            }
            let marks = match what {
                "often" | "not" | "part" => [mark()?, 0],
                "next" => [mark()?, mark()?],
                "pushes" | "day" => [0, 0],
                _ => return None,
            };
            let mut numbers = Vec::with_capacity(9);
            for word in words {
                numbers.push(word.parse::<f32>().ok().filter(|v| v.is_finite())?);
            }
            match (what, numbers.as_slice()) {
                ("pushes", [gain, span, a, b, c, d, fast, off @ ..]) => {
                    all.gain = gain.clamp(-tune::GAIN_MOST, tune::GAIN_MOST);
                    all.span = span.clamp(-tune::SPAN_MOST, tune::SPAN_MOST);
                    all.turns = [a, b, c, d].map(|t| t.clamp(-tune::TURN_MOST, tune::TURN_MOST));
                    all.fast = fast.clamp(-1.0, 1.0);
                    if let ([turn, far, flicks], true) = (off, new) {
                        let keep =
                            |v: f32, usual: f32| v.clamp(usual * tune::SPREADS.0, usual * tune::SPREADS.1);
                        all.flicks = flicks.clamp(0.0, 1_000.0);
                        all.off =
                            Vec2::new(keep(*turn, lock_on::ANGLE_SPREAD), keep(*far, lock_on::REACH_SPREAD));
                    }
                }
                ("day", [day, meant, first]) if all.days.len() < tune::DAYS => {
                    let day = Day { day: *day as u32, meant: *meant as u32, first: *first as u32 };
                    all.days.push(day);
                }
                // The old file gave the same places other marks.
                (_, [_]) if !new => {}
                (_, [times]) => {
                    let known = all.programs.get_mut(&program?)?;
                    let times = times.clamp(0.0, 1e6);
                    match what {
                        "often" => known.often.insert(marks[0], times),
                        "not" => known.not.insert(marks[0], times),
                        "part" => known.parts.insert(u8::try_from(marks[0]).ok()?, times),
                        _ => known.next.insert((marks[0], marks[1]), times),
                    };
                }
                _ => return None,
            }
        }
        if !new {
            all.programs.clear();
        }
        Some(all)
    }
}

/// Moves shares towards what was counted, the more the more was counted.
/// `need` is how many clicks weigh as much as what was thought before. Only
/// things that are on the screen now are counted.
fn blend(share: &mut [f32], need: f32, count: impl Fn(usize) -> f32) {
    let counts: Vec<f32> = (0..share.len()).map(count).collect();
    let all: f32 = counts.iter().sum();
    if all > 0.0 {
        for (share, count) in share.iter_mut().zip(counts) {
            *share = (count + need * *share) / (all + need);
        }
    }
}

/// Keeps a list short by dropping what counts least.
fn forget_the_least<K: Copy + Ord>(times: &mut BTreeMap<K, f32>) {
    if times.len() > tune::THINGS {
        let mut sorted: Vec<f32> = times.values().copied().collect();
        sorted.sort_by(f32::total_cmp);
        let limit = sorted.get(tune::THINGS / 4).copied().unwrap_or(0.0);
        times.retain(|_, t| *t > limit);
        while times.len() > tune::THINGS {
            times.pop_first();
        }
    }
}

#[cfg(test)]
mod tests;
