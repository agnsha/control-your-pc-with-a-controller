//! What the app has learned about the person: how far and which way their
//! flicks go, and what they usually click in each program.
//!
//! Everything here is numbers. Programs and things on the screen are known by
//! marks made from a file name or from sizes and places, never by their words.

use crate::Desk;
use model::tuning::{habits as tune, lock_on};
use model::{Area, Target, TargetKind, Vec2};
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
    /// How often one was clicked right after something else. What that was is
    /// one number, see [`Habits::before`].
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
    /// The programs and things clicked last, the latest first.
    last: [Option<(u64, u64)>; 3],
    /// The share of sure guesses about the next click that were right lately.
    /// Some people go about in no order, and then none is worth showing.
    right: f32,
    /// How the last days went: flicks, and those that were right at once.
    days: Vec<Day>,
    /// The same for practice, since the app was started. The file has none.
    practice: Day,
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
            last: [None; 3],
            right: tune::RIGHT_AT_FIRST,
            days: Vec::new(),
            practice: Day::default(),
            today: 0,
        }
    }
}

/// One of the parts of the screen that `parts` counts in.
pub(crate) fn part_of(area: Area, screen: Area) -> u8 {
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

    /// The thing this person most likely goes to next, and how sure that is,
    /// from 0 to 1.
    pub(crate) fn next_guess(&self, desk: &Desk<'_>) -> Option<(Target, f32)> {
        let shares = self.likely(desk).into_iter().map(f32::exp).zip(desk.targets);
        // Nobody goes to where they have just been. Where the pointer is does
        // not count, so that the guess stays the same while it moves.
        let here = self.last[0].filter(|(program, _)| *program == desk.program).map(|(_, mark)| mark);
        let away = |t: &Target| t.kind != TargetKind::Scroll && Some(t.mark) != here;
        let (mut whole, mut best) = (0.0, None);
        for (share, target) in shares.filter(|(_, t)| away(t)) {
            whole += share;
            best = best.filter(|(most, _)| *most >= share).or(Some((share, target)));
        }
        best.map(|(share, target)| (*target, share / whole))
    }

    /// Whether guesses about the next click were right often enough to show.
    pub(crate) fn is_worth_showing(&self) -> bool {
        self.right >= tune::RIGHT_LEAST
    }

    /// How likely each thing on the screen is what this person wants next,
    /// before the flick is looked at. The answer is the logarithm of a share,
    /// so all of them together are about one.
    ///
    /// It asks one opinion after the other, from the most general to the most
    /// special: what people usually click, where on the screen clicks go,
    /// which thing is clicked often, and what came next after each of
    /// [`Self::before`]. Each starts from the one before and moves away from it
    /// as far as there are clicks to show for it.
    pub(crate) fn likely(&self, desk: &Desk<'_>) -> Vec<f32> {
        let targets = desk.targets;
        let usual = |t: &Target| (t.likely.clamp(-tune::USUAL_MOST, tune::USUAL_MOST) * tune::USUAL).exp();
        let mut share: Vec<f32> = targets.iter().map(usual).collect();
        let whole: f32 = share.iter().sum();
        share.iter_mut().for_each(|p| *p /= whole.max(f32::MIN_POSITIVE));
        let of_one = |share: &f32| share.max(1e-9).ln();
        let Some(known) = self.programs.get(&desk.program) else { return share.iter().map(of_one).collect() };
        let sorted = |name: &dyn Fn(&Target) -> u64| {
            let mut all: Vec<(u64, usize)> = targets.iter().zip(0..).map(|(t, i)| (name(t), i)).collect();
            all.sort_unstable();
            all
        };
        let marks = sorted(&|t| t.mark);
        let before = self.before(desk.program);
        let mut counts = vec![0.0; targets.len()];
        for (opinion, mut need) in tune::NEEDS.into_iter().enumerate() {
            let all = match opinion {
                0 => {
                    let parts = sorted(&|t| part_of(t.area, desk.screen).into());
                    spread(known.parts.iter().map(|(part, n)| (u64::from(*part), *n)), &parts, &mut counts)
                }
                1 => spread(known.often.iter().map(|(mark, n)| (*mark, *n)), &marks, &mut counts),
                _ => {
                    let Some(before) = before.get(opinion - 2).copied().flatten() else { continue };
                    let row = known.next.range((before, 0)..=(before, u64::MAX));
                    // Many different things came next, so one of them says less.
                    need *= row.clone().count() as f32;
                    // What came after an older click may be done already.
                    let since = self.last.iter().take(4_usize.saturating_sub(opinion)).flatten();
                    let done = |mark: u64| since.clone().any(|(_, last)| *last == mark);
                    let row = row.map(|((_, mark), n)| (*mark, *n)).filter(|(mark, _)| !done(*mark));
                    spread(row, &marks, &mut counts)
                }
            };
            if all > 0.0 {
                for (share, count) in share.iter_mut().zip(&mut counts) {
                    *share = (std::mem::take(count) + need * *share) / (all + need);
                }
            }
        }
        let not = |t: &Target| known.not.get(&t.mark).copied().unwrap_or(0.0);
        share.iter().zip(targets).map(|(share, t)| of_one(share) - tune::NOT * not(t)).collect()
    }

    /// What came before, seen in five ways: the click before the one before
    /// the last, the one before the last, another program, the last one, and
    /// the last two together. The first two help somebody back to what they
    /// were doing after a click in between.
    fn before(&self, program: u64) -> [Option<u64>; OPINIONS - 2] {
        // Things in other programs count too, under a number of their own.
        let mark = |(of, mark): (u64, u64)| if of == program { mark } else { mixed(of, mark) };
        let [last, older, oldest] = self.last.map(|l| l.map(mark));
        let comes_in = self.last[0].is_none_or(|(of, _)| of != program);
        [oldest, older, comes_in.then_some(0), last, last.zip(older).map(|(l, o)| mixed(o, l))]
    }

    /// Something was clicked. In program 0, the app's own window or one that
    /// nobody knows, this says nothing about habits.
    pub(crate) fn clicked(&mut self, desk: &Desk<'_>, target: &Target) {
        let program = desk.program;
        if program == 0 {
            return;
        }
        let again = self.last[0] == Some((program, target.mark));
        if !self.programs.contains_key(&program) && self.programs.len() >= tune::PROGRAMS {
            // The one with the fewest clicks goes.
            let clicks = |known: &Program| known.often.values().sum::<f32>();
            let least = self.programs.iter().min_by(|a, b| clicks(a.1).total_cmp(&clicks(b.1)));
            if let Some(least) = least.map(|(name, _)| *name) {
                self.programs.remove(&least);
            }
        }
        // Also while none are shown, so that it notices when they get better.
        if let Some((guess, _)) =
            self.next_guess(desk).filter(|(_, sure)| !again && *sure >= tune::SHOWN_FROM)
        {
            let right = f32::from(u8::from(guess.mark == target.mark));
            self.right += (right - self.right) * tune::RIGHT_LEARNS;
        }
        let before = self.before(program);
        let known = self.programs.entry(program).or_default();
        // What was there and not wanted fades faster than what was not there,
        // such as the things on another page.
        for (mark, times) in &mut known.often {
            let is_there = desk.targets.iter().any(|t| t.mark == *mark);
            *times *= if is_there { tune::FADES } else { tune::FADES_AWAY };
        }
        known.next.values_mut().for_each(|t| *t *= tune::FADES_AWAY);
        known.parts.values_mut().for_each(|t| *t *= tune::FADES);
        known.not.values_mut().for_each(|t| *t *= tune::FADES);
        known.not.remove(&target.mark);
        *known.often.entry(target.mark).or_default() += 1.0;
        *known.parts.entry(part_of(target.area, desk.screen)).or_default() += 1.0;
        forget_the_least(&mut known.often, tune::THINGS);
        if again {
            return;
        }
        // The first two are looked up only, or they would say what comes
        // after the next one.
        for before in before.into_iter().skip(2).flatten() {
            // Only what is known about this very place fades here.
            let row = (before, 0)..=(before, u64::MAX);
            known.next.range_mut(row).for_each(|(_, t)| *t *= tune::NEXT_FADES);
            *known.next.entry((before, target.mark)).or_default() += 1.0;
        }
        forget_the_least(&mut known.next, tune::STEPS);
        self.last = [Some((program, target.mark)), self.last[0], self.last[1]];
    }

    /// A flick landed on something that was not meant.
    pub(crate) fn not_this(&mut self, program: u64, mark: u64) {
        if program == 0 {
            return;
        }
        let known = self.programs.entry(program).or_default();
        let not = known.not.entry(mark).or_default();
        *not = (*not + 1.0).min(tune::NOT_MOST);
        forget_the_least(&mut known.not, tune::THINGS);
    }

    /// Something was reached with this many flicks.
    pub(crate) fn reached(&mut self, program: u64, flicks: u32) {
        let right = u32::from(flicks == 1);
        if program == 0 {
            // Practice in the app's own window is no part of the day.
            self.practice.meant += 1;
            self.practice.first += right;
            return;
        }
        let day = self.today;
        if self.days.last().is_none_or(|last| last.day != day) {
            self.days.push(Day { day, ..Day::default() });
            let old = self.days.len().saturating_sub(tune::DAYS);
            self.days.drain(..old);
        }
        if let Some(today) = self.days.last_mut() {
            today.meant += 1;
            today.first += right;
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

    /// How practice in the app's own window went, since the app was started.
    #[must_use]
    pub const fn practice(&self) -> Day {
        self.practice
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
        *self == Self { last: self.last, today: self.today, practice: self.practice, ..Self::default() }
    }

    /// Writes the file.
    #[must_use]
    pub fn to_text(&self) -> String {
        let turns: String = self.turns.iter().map(|turn| format!(" {turn:.3}")).collect();
        let mut lines = vec![
            "habits 3".to_owned(),
            format!(
                "pushes {:.3} {:.3}{turns} {:.3} {:.3} {:.3} {:.1}",
                self.gain, self.span, self.fast, self.off.x, self.off.y, self.flicks
            ),
            format!("right {:.3}", self.right),
        ];
        lines.extend(self.days.iter().map(|d| format!("day {} {} {}", d.day, d.meant, d.first)));
        for (program, known) in &self.programs {
            lines.push(format!("program {program:x}"));
            let list = |name: &'static str, all: &BTreeMap<u64, f32>| -> Vec<String> {
                all.iter().map(|(mark, times)| format!("{name} {mark:x} {times:.3}")).collect()
            };
            lines.extend(list("often", &known.often));
            lines.extend(list("not", &known.not));
            lines.extend(known.parts.iter().map(|(part, times)| format!("part {part:x} {times:.3}")));
            let next = known.next.iter();
            lines.extend(next.map(|((from, to), times)| format!("next {from:x} {to:x} {times:.3}")));
        }
        lines.push(String::new());
        lines.join("\n")
    }

    /// Reads the file, also those of versions 0.3 and 1.0. A damaged one gives
    /// `None`, and learning starts over.
    #[must_use]
    pub fn from_text(text: &str) -> Option<Self> {
        let mut lines = text.lines();
        let version = match lines.next()? {
            "habits 3" => 3,
            "habits 2" => 2,
            "habits 1" => 1,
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
                "pushes" | "right" | "day" => [0, 0],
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
                    if let ([turn, far, flicks], 2..) = (off, version) {
                        let keep =
                            |v: f32, usual: f32| v.clamp(usual * tune::SPREADS.0, usual * tune::SPREADS.1);
                        all.flicks = flicks.clamp(0.0, 1_000.0);
                        all.off =
                            Vec2::new(keep(*turn, lock_on::ANGLE_SPREAD), keep(*far, lock_on::REACH_SPREAD));
                    }
                }
                ("right", [right]) => all.right = right.clamp(0.0, 1.0),
                ("day", [day, meant, first]) if all.days.len() < tune::DAYS => {
                    let day = Day { day: *day as u32, meant: *meant as u32, first: *first as u32 };
                    all.days.push(day);
                }
                // The old file gave the same places other marks.
                (_, [_]) if version == 1 => {}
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
        if version == 1 {
            all.programs.clear();
        }
        if version < 3 {
            // Since then how far a flick goes depends on how far the stick was
            // pushed, so what was known about distances is wrong now.
            let new = Self::default();
            (all.gain, all.span, all.off.y, all.flicks) = (new.gain, new.span, new.off.y, new.flicks);
        }
        // Version 1.0 learned the practice in the app's own window as a habit.
        all.programs.remove(&tune::OWN_BEFORE);
        Some(all)
    }
}

const OPINIONS: usize = tune::NEEDS.len();

/// One number from two, for which their order counts.
fn mixed(a: u64, b: u64) -> u64 {
    (a.rotate_left(29) ^ b).wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1
}

/// Hands counts to the things on the screen that they are about, and gives
/// their sum. Things that can't be told apart share theirs.
fn spread(known: impl Iterator<Item = (u64, f32)>, things: &[(u64, usize)], counts: &mut [f32]) -> f32 {
    let mut all = 0.0;
    for (name, times) in known {
        let from = things.partition_point(|(n, _)| *n < name);
        let same = things.iter().skip(from).take_while(|(n, _)| *n == name);
        let many = same.clone().count();
        if many > 0 {
            all += times;
            let each = times / many as f32;
            same.for_each(|(_, i)| counts.get_mut(*i).into_iter().for_each(|c| *c = each));
        }
    }
    all
}

/// Keeps a list short by dropping what counts least.
fn forget_the_least<K: Copy + Ord>(times: &mut BTreeMap<K, f32>, most: usize) {
    if times.len() > most {
        let mut sorted: Vec<f32> = times.values().copied().collect();
        sorted.sort_by(f32::total_cmp);
        let limit = sorted.get(most / 4).copied().unwrap_or(0.0);
        times.retain(|_, t| *t > limit);
        while times.len() > most {
            times.pop_first();
        }
    }
}

#[cfg(test)]
mod tests;
