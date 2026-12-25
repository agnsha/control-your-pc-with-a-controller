//! What the app has learned about the person: how far and which way their
//! flicks go, and what they usually click in each program.
//!
//! Everything here is numbers. Programs and things on the screen are known by
//! marks made from a file name or from sizes and places, never by their words.

use model::Vec2;
use model::tuning::{habits as tune, lock_on};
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

#[derive(Clone, Debug, Default, PartialEq)]
struct Program {
    /// How often each thing was clicked. Below zero when it was landed on by
    /// mistake more often.
    often: BTreeMap<u64, f32>,
    /// How often one was clicked right after the other.
    next: BTreeMap<(u64, u64), f32>,
}

/// Learned from clicks, and kept in a small file.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Habits {
    /// How much further than usual this person's pushes should go, as a power
    /// of e, and how much more that is for a hard push than for a light one.
    gain: f32,
    span: f32,
    /// Radians that flicks to the right, down, left and up are turned.
    turns: [f32; 4],
    /// Stick travel a second of this person's fast pushes, as a power of e
    /// times the usual one.
    fast: f32,
    programs: BTreeMap<u64, Program>,
    /// The program and thing clicked last.
    last: Option<(u64, u64)>,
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

    /// How likely a thing is from habit alone. Zero means nothing is known.
    pub(crate) fn likes(&self, program: u64, mark: u64) -> f32 {
        let Some(known) = self.programs.get(&program) else { return 0.0 };
        let often = known.often.get(&mark).copied().unwrap_or(0.0);
        let after = self
            .last
            .filter(|(p, _)| *p == program)
            .and_then(|(_, last)| known.next.get(&(last, mark)).copied())
            .unwrap_or(0.0);
        let grows = |times: f32| if times >= 0.0 { times.ln_1p() } else { times };
        tune::OFTEN * grows(often) + tune::NEXT * grows(after)
    }

    /// Something was clicked.
    pub(crate) fn clicked(&mut self, program: u64, mark: u64) {
        if !self.programs.contains_key(&program) && self.programs.len() >= tune::PROGRAMS {
            self.programs.pop_first();
        }
        let known = self.programs.entry(program).or_default();
        *known.often.entry(mark).or_default() += 1.0;
        if let Some((before, last)) = self.last
            && before == program
            && last != mark
        {
            *known.next.entry((last, mark)).or_default() += 1.0;
        }
        forget_the_least(&mut known.often);
        forget_the_least(&mut known.next);
        self.last = Some((program, mark));
    }

    /// The pointer landed on something that was not meant.
    pub(crate) fn not_this(&mut self, program: u64, mark: u64) {
        if let Some(known) = self.programs.get_mut(&program) {
            let often = known.often.entry(mark).or_default();
            *often = (*often - 0.5).max(-1.0);
        }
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
        let share = tune::LEARNS * sure;
        let off = (far / start.wanted / self.stretch(start.share)).ln();
        self.gain = (self.gain + share * off).clamp(-tune::GAIN_MOST, tune::GAIN_MOST);
        // Half of the strengths lie within a quarter of the middle, so four
        // times the change moves this about as fast.
        let span = self.span + share * 4.0 * off * (start.share - 0.5);
        self.span = span.clamp(-tune::SPAN_MOST, tune::SPAN_MOST);
        if let Some(known) = self.turns.get_mut(quarter(start.toward)) {
            *known += share * (turn - *known);
            *known = known.clamp(-tune::TURN_MOST, tune::TURN_MOST);
        }
    }

    /// Is there anything to forget?
    #[must_use]
    pub fn is_empty(&self) -> bool {
        *self == Self { last: self.last, ..Self::default() }
    }

    /// Writes the file.
    #[must_use]
    pub fn to_text(&self) -> String {
        let turns: String = self.turns.iter().map(|turn| format!(" {turn}")).collect();
        let mut lines =
            vec!["habits 1".to_owned(), format!("pushes {} {}{turns} {}", self.gain, self.span, self.fast)];
        for (program, known) in &self.programs {
            lines.push(format!("program {program:x}"));
            lines.extend(known.often.iter().map(|(mark, times)| format!("often {mark:x} {times}")));
            let next = known.next.iter();
            lines.extend(next.map(|((from, to), times)| format!("next {from:x} {to:x} {times}")));
        }
        lines.push(String::new());
        lines.join("\n")
    }

    /// Reads the file. A damaged one gives `None`, and learning starts over.
    #[must_use]
    pub fn from_text(text: &str) -> Option<Self> {
        let number = |word: Option<&str>| word?.parse::<f32>().ok().filter(|v| v.is_finite());
        let mark = |word: Option<&str>| u64::from_str_radix(word?, 16).ok();
        let mut lines = text.lines();
        if lines.next()? != "habits 1" {
            return None;
        }
        let mut all = Self::default();
        let mut program = 0;
        for line in lines {
            let mut words = line.split(' ');
            match words.next()? {
                "pushes" => {
                    all.gain = number(words.next())?.clamp(-tune::GAIN_MOST, tune::GAIN_MOST);
                    all.span = number(words.next())?.clamp(-tune::SPAN_MOST, tune::SPAN_MOST);
                    for turn in &mut all.turns {
                        *turn = number(words.next())?.clamp(-tune::TURN_MOST, tune::TURN_MOST);
                    }
                    all.fast = number(words.next())?.clamp(-1.0, 1.0);
                }
                "program" => {
                    program = mark(words.next())?;
                    all.programs.insert(program, Program::default());
                }
                "often" => {
                    let known = all.programs.get_mut(&program)?;
                    known.often.insert(mark(words.next())?, number(words.next())?);
                }
                "next" => {
                    let known = all.programs.get_mut(&program)?;
                    known.next.insert((mark(words.next())?, mark(words.next())?), number(words.next())?);
                }
                _ => return None,
            }
        }
        Some(all)
    }
}

/// Keeps a list short, and everything on it a little less sure when it is
/// full, so that old habits fade.
fn forget_the_least<K: Copy + Ord>(times: &mut BTreeMap<K, f32>) {
    if times.len() > tune::THINGS {
        times.values_mut().for_each(|t| *t *= 0.7);
        times.retain(|_, t| t.abs() > 0.75);
        while times.len() > tune::THINGS {
            times.pop_first();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RIGHT: Vec2 = Vec2::new(1.0, 0.0);

    #[test]
    fn a_person_who_always_pushes_too_little_is_understood_after_a_while() {
        let mut habits = Habits::default();
        for _ in 0..40 {
            let start = Start { from: Vec2::ZERO, toward: RIGHT, wanted: 200.0, share: 0.5 };
            habits.learn(start, Vec2::new(300.0, 30.0), 1.0);
        }
        assert!((habits.stretch(0.5) - 1.5).abs() < 0.05, "{}", habits.stretch(0.5));
        let meant = habits.straighten(RIGHT);
        assert!((meant.y / meant.x - 0.1).abs() < 0.02, "{meant:?}");
        let up = Vec2::new(0.0, -1.0);
        assert_eq!(habits.straighten(up), up, "nothing is known about this way");
    }

    #[test]
    fn what_very_fast_means_follows_the_hand() {
        for usual in [25.0, 60.0] {
            let mut habits = Habits::default();
            for i in 0..200 {
                habits.pushed(usual * (0.8 + (i % 10) as f32 * 0.04));
            }
            let needs = habits.swipe_speed();
            assert!((1.2..1.6).contains(&(needs / usual)), "{usual}: {needs}");
            habits.not_a_swipe(needs * 1.2);
            assert!(habits.swipe_speed() > needs, "a mistake makes it more careful");
        }
    }

    #[test]
    fn light_and_hard_pushes_are_learned_apart_and_so_is_each_way() {
        let ways = [RIGHT, Vec2::new(0.0, 1.0), Vec2::new(-1.0, 0.0), Vec2::new(0.0, -1.0)];
        for (nth, toward) in ways.into_iter().enumerate() {
            let mut habits = Habits::default();
            for i in 0..400 {
                // Light pushes fall short, hard ones go too far, and all lean
                // to one side.
                let (share, times) = if i % 2 == 0 { (0.2, 1.3) } else { (0.8, 0.77) };
                let start = Start { from: Vec2::new(500.0, 400.0), toward, wanted: 200.0, share };
                habits.learn(start, start.from + turned(toward, 0.1) * (200.0 * times), 1.0);
            }
            assert!((habits.stretch(0.2) - 1.3).abs() < 0.08, "{}", habits.stretch(0.2));
            assert!((habits.stretch(0.8) - 0.77).abs() < 0.08, "{}", habits.stretch(0.8));
            for (other, way) in ways.into_iter().enumerate() {
                let turn = turn_between(way, habits.straighten(way));
                let wanted = if other == nth { 0.1 } else { 0.0 };
                assert!((turn - wanted).abs() < 0.01, "{nth} {other}: {turn}");
            }
        }
    }

    #[test]
    fn a_mistaken_flick_moves_the_limit_half_way_above_it() {
        let mut habits = Habits::default();
        let needs = habits.swipe_speed();
        let speed = needs * 1.3;
        habits.not_a_swipe(speed);
        let expected = (needs * speed * 1.03).sqrt();
        assert!((habits.swipe_speed() / expected - 1.0).abs() < 0.001, "{}", habits.swipe_speed());
        habits.not_a_swipe(needs * 0.5);
        assert!((habits.swipe_speed() / expected - 1.0).abs() < 0.001, "never easier");
    }

    #[test]
    fn several_programs_are_kept_apart_and_none_is_forgotten_early() {
        let mut habits = Habits::default();
        for program in 1..=5 {
            habits.clicked(program, 10);
            habits.clicked(program, 10);
        }
        assert_eq!(habits.programs.len(), 5);
        assert!(habits.programs.values().all(|known| known.next.is_empty() && known.often.len() == 1));
        assert!(habits.likes(1, 10) > 0.0);
    }

    #[test]
    fn a_click_somewhere_else_teaches_nothing() {
        let mut habits = Habits::default();
        let start = Start { from: Vec2::ZERO, toward: RIGHT, wanted: 200.0, share: 0.5 };
        habits.learn(start, Vec2::new(-300.0, 0.0), 1.0);
        habits.learn(start, Vec2::new(5_000.0, 0.0), 1.0);
        habits.learn(start, Vec2::ZERO, 1.0);
        assert!(habits.is_empty());
    }

    #[test]
    fn what_is_clicked_often_or_next_becomes_likely() {
        let mut habits = Habits::default();
        for _ in 0..5 {
            habits.clicked(1, 10);
            habits.clicked(1, 20);
        }
        habits.clicked(1, 10);
        assert!(habits.likes(1, 20) > habits.likes(1, 10), "20 always follows 10");
        assert_eq!(habits.likes(2, 20), 0.0, "another program");
        assert_eq!(habits.likes(1, 30), 0.0);
        habits.not_this(1, 30);
        assert!(habits.likes(1, 30) < 0.0);
    }

    #[test]
    fn it_reads_back_as_written_and_stays_small() {
        let mut habits = Habits::default();
        for i in 0..30_000_u64 {
            habits.clicked(i % 90, i.wrapping_mul(7_919) % 1_000);
        }
        let start = Start { from: Vec2::ZERO, toward: RIGHT, wanted: 200.0, share: 0.5 };
        habits.learn(start, Vec2::new(250.0, 10.0), 0.5);
        assert!(habits.programs.len() <= tune::PROGRAMS);
        let text = habits.to_text();
        assert!(text.len() < 2_000_000, "{}", text.len());
        habits.last = None;
        assert_eq!(Habits::from_text(&text), Some(habits));
        for damaged in
            ["", "habits 2", "habits 1\npushes NaN 0 0 0 0 0 0", "habits 1\noften 1 1", "habits 1\n\n"]
        {
            assert_eq!(Habits::from_text(damaged), None, "{damaged:?}");
        }
    }
}
