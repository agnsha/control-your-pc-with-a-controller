//! The pointer as it was in version 0.2.2, kept only to measure against.
//!
//! The pointer that locks on to things.
//!
//! Pushing the stick jumps to a button, link or other target in that
//! direction. How fast the stick was pushed says how far away: a slow push
//! takes the nearest, a flick goes across the screen. Holding the stick on
//! after the jump moves the pointer freely, and letting go near something
//! settles on it.
//!
//! Where the targets come from is somebody else's business: this part gets a
//! plain list. With an empty list the stick simply moves the pointer.

#![allow(dead_code)]

use super::Steer;
use crate::Desk;
use model::tuning::moving;

use model::{Target, Vec2};

#[derive(Clone, Copy, Debug, Default)]
enum Push {
    #[default]
    Rest,
    /// Pushed just now; its speed is still being measured.
    Rising { since_us: u64, from: f32, most: Vec2, most_us: u64 },
    /// The jump was made. Held on for longer, the pointer moves freely.
    Held { since_us: u64, free: bool },
}

#[derive(Clone, Copy, Debug)]
struct Glide {
    from: Vec2,
    to: Vec2,
    since_us: u64,
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct LockOn {
    push: Push,
    glide: Option<Glide>,
    tilt_before: f32,
}

impl LockOn {
    /// `share` slows the free movement; `jumps` is off while dragging or when
    /// the person switched locking on off.
    pub(crate) fn step(
        &mut self,
        stick: Vec2,
        time_us: u64,
        dt: f32,
        desk: &Desk<'_>,
        share: f32,
        jumps: bool,
    ) -> Option<Steer> {
        let stick = if stick.is_finite() { stick } else { Vec2::ZERO };
        let tilt = stick.length();
        let before = std::mem::replace(&mut self.tilt_before, tilt);
        if !jumps || desk.targets.is_empty() {
            self.push = Push::Rest;
            self.glide = None;
            return free(stick, dt, desk, share);
        }
        match self.push {
            Push::Rest if tilt >= tune::PUSH_STARTS => {
                self.push = Push::Rising { since_us: time_us, from: before, most: stick, most_us: time_us };
                self.judge(stick, time_us, dt, desk);
            }
            Push::Rest => {}
            Push::Rising { since_us, from, most, most_us } if tilt < moving::STICK_DEAD => {
                // Over before it could be judged. A light flick counts, but a
                // stick that swings past the middle on its way back does not.
                if most.length() >= tune::FLICK_LEAST {
                    let took = most_us.saturating_sub(since_us) as f32 / 1_000_000.0 + dt.max(0.001);
                    self.jump(most, (most.length() - from).max(0.0) / took, time_us, desk);
                }
                self.push = Push::Rest;
            }
            Push::Rising { .. } => self.judge(stick, time_us, dt, desk),
            Push::Held { free: was_free, .. } if tilt < moving::STICK_DEAD => {
                self.push = Push::Rest;
                if was_free && let Some(to) = settle(desk) {
                    self.glide = Some(Glide { from: desk.pointer, to, since_us: time_us });
                }
            }
            Push::Held { since_us, free: was_free } => {
                if was_free || time_us.saturating_sub(since_us) >= tune::FREE_AFTER_US {
                    self.push = Push::Held { since_us, free: true };
                    self.glide = None;
                    return free(stick, dt, desk, share);
                }
            }
        }
        self.glide_on(time_us)
    }

    /// Jumps the rest of the way at once, as before a click.
    pub(crate) fn finish(&mut self) -> Option<Vec2> {
        self.glide.take().map(|g| g.to)
    }

    pub(crate) fn stop(&mut self) {
        *self = Self::default();
    }

    /// Decides on a jump once the push has shown how fast it is.
    fn judge(&mut self, stick: Vec2, time_us: u64, dt: f32, desk: &Desk<'_>) {
        let Push::Rising { since_us, from, most, most_us } = &mut self.push else { return };
        let tilt = stick.length();
        if tilt > most.length() {
            (*most, *most_us) = (stick, time_us);
        }
        let (since_us, from) = (*since_us, *from);
        let waited_us = time_us.saturating_sub(since_us);
        if tilt < tune::PUSH_SEEN && waited_us < tune::JUDGE_AFTER_US {
            return;
        }
        // The first reading of a push is one step old already.
        let took = waited_us as f32 / 1_000_000.0 + dt.max(0.001);
        let speed = (tilt - from).max(0.0) / took;
        self.push = Push::Held { since_us: time_us, free: false };
        self.jump(stick, speed, time_us, desk);
    }

    fn jump(&mut self, stick: Vec2, speed: f32, time_us: u64, desk: &Desk<'_>) {
        let reach = reach_for(speed) * desk.screen.size().x;
        let toward = stick * (1.0 / stick.length().max(f32::EPSILON));
        // The next jump starts from where a running one is going.
        let start = self.glide.map_or(desk.pointer, |g| g.to);
        if let Some(to) = pick(desk.targets, start, toward, reach) {
            self.glide = Some(Glide { from: desk.pointer, to, since_us: time_us });
        }
    }

    fn glide_on(&mut self, time_us: u64) -> Option<Steer> {
        let glide = self.glide?;
        let done = time_us.saturating_sub(glide.since_us) as f32 / tune::GLIDE_US as f32;
        if done >= 1.0 {
            self.glide = None;
            return Some(Steer::Landed(glide.to));
        }
        // Fast at first and gentle at the end.
        let left = 1.0 - done;
        Some(Steer::To(glide.from.lerp(glide.to, 1.0 - left * left * left)))
    }
}

/// Plain pointer movement: small pushes are slow, big ones fast.
fn free(stick: Vec2, dt: f32, desk: &Desk<'_>, share: f32) -> Option<Steer> {
    let by = bend(stick, moving::STICK_DEAD, moving::STICK_CURVE)
        * (moving::POINTER_SPEED * desk.screen.size().x * dt * share);
    (by != Vec2::ZERO).then_some(Steer::By(by))
}

/// Takes the dead zone out of a stick and bends the rest.
pub(crate) fn bend(stick: Vec2, dead: f32, curve: f32) -> Vec2 {
    let tilt = stick.length();
    if tilt <= dead || !tilt.is_finite() {
        return Vec2::ZERO;
    }
    let live = ((tilt - dead) / (1.0 - dead)).min(1.0);
    stick * (live.powf(curve) / tilt)
}

/// Share of the screen's width that a push of this speed asks for.
fn reach_for(speed: f32) -> f32 {
    let quick = (speed / tune::SLOW_PUSH).ln() / (tune::FAST_PUSH / tune::SLOW_PUSH).ln();
    tune::FURTHEST * quick.clamp(0.0, 1.0).powf(tune::REACH_CURVE)
}

/// The point to land on: the best target in a direction, about `reach`
/// pixels away. A reach of nothing means the nearest one.
fn pick(targets: &[Target], from: Vec2, toward: Vec2, reach: f32) -> Option<Vec2> {
    targets
        .iter()
        .filter(|t| !t.area.contains(from))
        .filter_map(|target| {
            let at = landing(target, from);
            let way = at - from;
            let far = way.length();
            let along = way.dot(toward);
            if far < 1.0 || along < far * tune::NARROWEST {
                return None;
            }
            let beside = (far * far - along * along).max(0.0).sqrt();
            Some(((along - reach).abs() + beside * tune::BESIDE_COSTS, at))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, at)| at)
}

/// Where on a target to land.
fn landing(target: &Target, from: Vec2) -> Vec2 {
    let size = target.area.size();
    let middle = target.area.middle();
    if size.x <= size.y * tune::WIDE {
        return middle;
    }
    // On a long line, such as one in a list, stay above or below where the
    // pointer was instead of swinging to the middle.
    let margin = size.y / 2.0;
    let x = from.x.max(target.area.min.x + margin).min(target.area.max.x - margin);
    Vec2::new(x, middle.y)
}

/// The nearest target when the stick is let go close to one.
fn settle(desk: &Desk<'_>) -> Option<Vec2> {
    let within = tune::SETTLE_WITHIN * desk.screen.size().x;
    if desk.targets.iter().any(|t| t.area.contains(desk.pointer)) {
        return None;
    }
    desk.targets
        .iter()
        .filter_map(|target| {
            let far = target.area.keep_inside(desk.pointer).distance(desk.pointer);
            (far <= within).then(|| (far, landing(target, desk.pointer)))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, at)| at)
}

mod tune {
    /// Stick travel, 0 to 1, where a push begins. Above the dead zone, so a
    /// worn stick never jumps by itself.
    pub(super) const PUSH_STARTS: f32 = 0.22;
    /// Stick travel at which a push has shown its speed.
    pub(super) const PUSH_SEEN: f32 = 0.85;
    /// Stick travel that a flick must have reached if it is over before it
    /// could be judged. A released stick swings back past the middle by up to
    /// about 0.35.
    pub(super) const FLICK_LEAST: f32 = 0.45;
    /// Microseconds after which a push is judged as it is. Longer would be
    /// felt as lag.
    pub(super) const JUDGE_AFTER_US: u64 = 70_000;
    /// Stick travel a second. This slow or slower goes to the nearest thing.
    pub(super) const SLOW_PUSH: f32 = 7.0;
    /// Stick travel a second. This fast or faster goes the furthest.
    pub(super) const FAST_PUSH: f32 = 45.0;
    /// Screen widths of the furthest jump.
    pub(super) const FURTHEST: f32 = 0.7;
    /// Below 1, middling pushes stay closer. Above, they go further.
    pub(super) const REACH_CURVE: f32 = 1.4;
    /// Things further off the pushed direction than this are not meant.
    /// Written as the cosine of 42 degrees.
    pub(super) const NARROWEST: f32 = 0.743;
    /// How many pixels along the push one pixel beside it is worth.
    pub(super) const BESIDE_COSTS: f32 = 2.2;
    /// Microseconds the pointer glides to its target. Seen, not waited for.
    pub(super) const GLIDE_US: u64 = 80_000;
    /// Microseconds a stick is held after a jump before the pointer moves
    /// freely.
    pub(super) const FREE_AFTER_US: u64 = 240_000;
    /// Screen widths. Letting go this close to something settles on it.
    pub(super) const SETTLE_WITHIN: f32 = 0.014;
    /// Targets wider than this many times their height are aimed at beside
    /// the pointer instead of in their middle.
    pub(super) const WIDE: f32 = 4.0;
}
