//! How things move: like something with a little weight.
//!
//! Every value that moves has a number of its own. It follows where it should
//! be, and keeps its speed when that changes half way, so nothing ever has to
//! finish before the next thing can begin. All of it is over in under 300
//! milliseconds, and nothing goes round and round for ever.

use std::collections::HashMap;

/// Seconds that a movement takes to look finished.
const MOVES: f32 = 0.24;
const FADES: f32 = 0.16;
/// Things leave faster than they come.
const LEAVES: f32 = 0.11;

#[derive(Clone, Copy, Debug)]
struct Value {
    at: f32,
    speed: f32,
    to: f32,
    /// When it may begin.
    from_s: f64,
    used: bool,
}

/// All values that move.
#[derive(Debug, Default)]
pub(crate) struct Motion {
    values: HashMap<u64, Value>,
    now_s: f64,
    step_s: f32,
    /// The person wants less movement. Things still fade.
    pub(crate) calm: bool,
    busy: bool,
}

impl Motion {
    /// A new picture begins.
    pub(crate) fn begin(&mut self, now_s: f64) {
        // After a rest, what moves next begins with its first small step.
        self.step_s = ((now_s - self.now_s) as f32).clamp(0.0, 0.05);
        if !self.busy {
            self.step_s = self.step_s.min(0.017);
        }
        self.now_s = now_s;
        self.busy = false;
        self.values.retain(|_, value| std::mem::take(&mut value.used));
    }

    /// Is anything still on its way?
    pub(crate) const fn is_busy(&self) -> bool {
        self.busy
    }

    pub(crate) const fn now_s(&self) -> f64 {
        self.now_s
    }

    /// Something else needs another picture soon.
    pub(crate) const fn keep_going(&mut self) {
        self.busy = true;
    }

    fn follow(&mut self, id: u64, start: f32, to: f32, takes: f32, wait: f32) -> f32 {
        let now_s = self.now_s;
        let value = self.values.entry(id).or_insert(Value {
            at: start,
            speed: 0.0,
            to: start,
            from_s: now_s + f64::from(wait),
            used: true,
        });
        value.used = true;
        value.to = to;
        if value.at == to && value.speed == 0.0 {
            return to;
        }
        self.busy = true;
        if now_s < value.from_s {
            return value.at;
        }
        // A spring that just doesn't swing over. Small steps keep it stable.
        let pull = 7.5 / takes;
        let mut left = self.step_s;
        while left > 0.0 {
            let dt = left.min(0.004);
            value.speed += ((to - value.at) * pull * pull - 2.0 * pull * value.speed) * dt;
            value.at += value.speed * dt;
            left -= dt;
        }
        if (value.at - to).abs() < 0.0015 * (1.0 + to.abs()) && value.speed.abs() < 0.05 * (1.0 + to.abs()) {
            (value.at, value.speed) = (to, 0.0);
        }
        value.at
    }

    /// Follows a place or a size.
    pub(crate) fn glide(&mut self, id: u64, to: f32) -> f32 {
        if self.calm {
            // Kept, so that nothing jumps when this is switched off.
            self.put(id, to);
            return to;
        }
        self.follow(id, to, to, MOVES, 0.0)
    }

    /// Puts it somewhere at once, as under a hand that drags it.
    pub(crate) fn put(&mut self, id: u64, to: f32) {
        self.values.insert(id, Value { at: to, speed: 0.0, to, from_s: 0.0, used: true });
    }

    /// Seconds since this was first asked for, as long as it is asked for in
    /// every picture.
    pub(crate) fn since(&mut self, id: u64) -> f32 {
        let now_s = self.now_s;
        let start = Value { at: 0.0, speed: 0.0, to: 0.0, from_s: now_s, used: true };
        let value = self.values.entry(id).or_insert(start);
        value.used = true;
        (now_s - value.from_s) as f32
    }

    /// Follows from another place when it is new.
    pub(crate) fn glide_from(&mut self, id: u64, start: f32, to: f32) -> f32 {
        if self.calm { self.glide(id, to) } else { self.follow(id, start, to, MOVES, 0.0) }
    }

    /// Follows how much of something is seen, from 0 to 1. Something new is
    /// there at once.
    pub(crate) fn fade(&mut self, id: u64, on: bool) -> f32 {
        let to = f32::from(u8::from(on));
        self.follow(id, to, to, if on { FADES } else { LEAVES }, 0.0).clamp(0.0, 1.0)
    }

    /// The same, but something new starts out unseen.
    pub(crate) fn appear(&mut self, id: u64, on: bool, wait: f32) -> f32 {
        let to = f32::from(u8::from(on));
        self.follow(id, 0.0, to, if on { MOVES } else { LEAVES }, wait).clamp(0.0, 1.0)
    }
}

/// One number for the name of a thing and its place in a row.
pub(crate) const fn id(name: &str, nth: usize) -> u64 {
    let (mut all, mut i) = (0xCBF2_9CE4_8422_2325 ^ nth as u64, 0);
    let bytes = name.as_bytes();
    while i < bytes.len() {
        all = (all ^ bytes[i] as u64).wrapping_mul(0x0000_0100_0000_01B3);
        i += 1;
    }
    all.rotate_left(17) ^ (nth as u64).wrapping_mul(0x9E37_79B9)
}

#[cfg(test)]
mod tests {
    use super::*;

    const THING: u64 = id("thing", 0);

    /// Seconds until it stands still, and the furthest it went.
    fn run(motion: &mut Motion, from_s: f64, to: f32) -> (f64, f32) {
        let (mut now_s, mut most) = (from_s, f32::MIN);
        loop {
            now_s += 1.0 / 60.0;
            motion.begin(now_s);
            most = most.max(motion.glide(THING, to));
            if !motion.is_busy() {
                return (now_s - from_s, most);
            }
            assert!(now_s - from_s < 2.0);
        }
    }

    #[test]
    fn it_arrives_soon_and_does_not_swing_over() {
        let mut motion = Motion::default();
        motion.begin(1.0);
        assert_eq!(motion.glide(THING, 0.0), 0.0);
        let (took, most) = run(&mut motion, 1.0, 100.0);
        assert!(took < 0.45 && most < 100.2, "{took} {most}");
    }

    #[test]
    fn it_turns_round_half_way_without_a_jump() {
        let mut motion = Motion::default();
        motion.begin(1.0);
        motion.glide(THING, 0.0);
        let mut before = 0.0;
        for i in 1..30 {
            motion.begin(1.0 + f64::from(i) / 60.0);
            let at = motion.glide(THING, if i < 5 { 100.0 } else { 0.0 });
            assert!((at - before).abs() < 40.0, "{i}: {before} to {at}");
            before = at;
        }
        assert!(before.abs() < 2.0);
    }

    #[test]
    fn with_less_movement_places_change_at_once_and_fading_stays() {
        let mut motion = Motion { calm: true, ..Motion::default() };
        motion.begin(1.0);
        motion.glide(THING, 0.0);
        motion.fade(7, false);
        motion.begin(1.016);
        assert_eq!(motion.glide(THING, 100.0), 100.0);
        let seen = motion.fade(7, true);
        assert!(seen > 0.0 && seen < 0.9, "{seen}");
    }

    #[test]
    fn a_long_pause_or_a_broken_clock_does_no_harm() {
        let mut motion = Motion::default();
        for (now_s, to) in [(1.0, 0.0), (9_000.0, 50.0), (3.0, 20.0), (3.0, 20.0), (4.0, 20.0)] {
            motion.begin(now_s);
            assert!((-1.0..=60.0).contains(&motion.glide(THING, to)));
        }
    }

    #[test]
    fn what_is_gone_is_forgotten() {
        let mut motion = Motion::default();
        motion.begin(1.0);
        motion.appear(3, true, 0.0);
        (0..60).for_each(|i| {
            motion.begin(1.0 + f64::from(i) / 60.0);
            motion.appear(3, true, 0.0);
        });
        motion.begin(3.0);
        motion.begin(4.0);
        assert!(motion.values.is_empty());
        assert!(motion.appear(3, true, 0.0) < 0.5, "it comes in again");
    }
}
