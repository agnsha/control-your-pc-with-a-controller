//! The pointer that locks on to things.
//!
//! A push of the right stick has a strength, made of how far and how fast it
//! goes. The strength says how far away the wanted thing is. Of everything on
//! the screen, the thing that fits the push best is taken (see `meant`), and the
//! pointer glides there and holds on:
//!
//! - A small push moves the pointer slowly, and never off the thing it is on.
//! - A clear push goes to another thing.
//! - Changing a push that is still held changes the choice, so pushing a
//!   little harder goes a little further.
//! - Holding the stick at the rim moves the pointer freely.
//!
//! Where the targets come from is somebody else's business: this part gets a
//! plain list. With an empty list the stick simply moves the pointer.

use crate::habits::{Habits, Start};
use crate::meant::{self, Strength};
use crate::{Desk, Preferences};
use model::tuning::{habits as habit, lock_on as tune, moving};
use model::{Area, Target, TargetKind, Vec2};

/// What the stick does to the pointer in one reading.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Steer {
    /// Put it here.
    To(Vec2),
    /// Arrived on a target with this step.
    Landed(Vec2),
    /// Move it by this much.
    By(Vec2),
    /// A very fast flick straight up (true) or down, and how fast.
    Swipe(bool, f32),
}

/// A push whose strength is still being measured.
#[derive(Clone, Copy, Debug)]
struct Rising {
    since_us: u64,
    most: Vec2,
    most_us: u64,
    /// Fastest so far, in stick travel a second.
    speed: f32,
    /// Where the stick was a moment ago, the oldest first, to measure its
    /// speed. Controllers send between 100 and 1000 readings a second, so
    /// these are apart by time and not by readings.
    before: [(f32, u64); 4],
}

/// A push that has been answered and is still held.
#[derive(Clone, Copy, Debug)]
struct Held {
    from: Vec2,
    /// How strong the push was, from 0 to 1, and how far the stick went.
    share: f32,
    most: f32,
    /// The stick when the target was chosen.
    chosen: Vec2,
    target: Option<Target>,
    /// Where the stick has been resting for a while.
    steady: Vec2,
    steady_us: u64,
    /// Since when it is at the rim.
    rim_us: Option<u64>,
}

#[derive(Clone, Copy, Debug, Default)]
enum Push {
    #[default]
    Rest,
    Rising(Rising),
    /// Too light to leave anything: slow and exact.
    Fine(Rising),
    Held(Held),
    Free {
        since_us: u64,
    },
    /// Done, until the stick is let go.
    Over,
}

#[derive(Clone, Copy, Debug)]
struct Glide {
    from: Vec2,
    to: Vec2,
    since_us: u64,
}

/// Flicks that belong together, until a click shows what they were for.
#[derive(Clone, Copy, Debug)]
struct Trail {
    first: Start,
    latest: Start,
    last_us: u64,
    flicks: u32,
    /// Landed on and left again without a click.
    passed: [u64; 4],
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct LockOn {
    push: Push,
    glide: Option<Glide>,
    tilt_before: f32,
    trail: Option<Trail>,
    /// What the pointer was put on last.
    on: Option<Target>,
    moved_us: u64,
}

impl LockOn {
    /// `share` slows the free movement; `jumps` is off while dragging or when
    /// the person switched locking on off.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn step(
        &mut self,
        stick: Vec2,
        time_us: u64,
        dt: f32,
        desk: &Desk<'_>,
        wishes: &Preferences,
        habits: &mut Habits,
        share: f32,
        jumps: bool,
    ) -> Option<Steer> {
        let stick = if stick.is_finite() { stick } else { Vec2::ZERO };
        let tilt = stick.length();
        let before = std::mem::replace(&mut self.tilt_before, tilt);
        if tilt >= tune::PUSH_STARTS {
            self.moved_us = time_us;
        }
        if !jumps {
            self.stop();
            return free(stick, dt, desk, share);
        }
        if let Push::Rest = self.push
            && tilt >= tune::PUSH_STARTS
        {
            // The push began one reading ago.
            let since_us = time_us.saturating_sub((dt * 1_000_000.0) as u64);
            let old = (before, since_us);
            self.push = Push::Rising(Rising {
                since_us,
                most: stick,
                most_us: time_us,
                speed: 0.0,
                before: [old; 4],
            });
        }
        match self.push {
            Push::Rest => {}
            Push::Over => {
                if tilt < moving::STICK_DEAD {
                    self.push = Push::Rest;
                }
            }
            Push::Rising(rising) => {
                let swipe = self.rise(rising, stick, time_us, desk, wishes, habits);
                if swipe.is_some() || desk.targets.is_empty() {
                    return swipe.or_else(|| free(stick, dt, desk, share));
                }
            }
            Push::Fine(light) if tilt < moving::STICK_DEAD => {
                self.push = Push::Rest;
                if time_us.saturating_sub(light.since_us) < tune::FLICK_US
                    && light.most.length() >= between(tune::CLEAR_FLICK, wishes.stickiness)
                {
                    self.jump(light, time_us, desk, wishes, habits);
                }
            }
            Push::Fine(light) if tilt >= clear_push(wishes) => {
                // A small push that has grown into a clear one.
                self.push =
                    Push::Rising(Rising { most: stick, most_us: time_us, since_us: time_us, ..light });
            }
            Push::Fine(mut light) => {
                if tilt > light.most.length() {
                    (light.most, light.most_us) = (stick, time_us);
                    self.push = Push::Fine(light);
                }
                return self.fine(stick, dt, desk, wishes, share);
            }
            Push::Held(_) if tilt < moving::STICK_DEAD => self.push = Push::Rest,
            Push::Held(held) => self.hold(held, stick, time_us, desk, wishes, habits),
            Push::Free { .. } if tilt < moving::STICK_DEAD => {
                self.push = Push::Rest;
                if let Some(target) = settle(desk, wishes) {
                    self.go(target, time_us, desk);
                }
            }
            Push::Free { since_us } => {
                self.on = None;
                let ramp = time_us.saturating_sub(since_us) as f32 / tune::FREE_RAMP_US;
                // With nothing to lock on to this is all there is, so no
                // waiting.
                let ramp = if desk.targets.is_empty() { 1.0 } else { ramp.clamp(0.15, 1.0) };
                let over = holder(desk).is_some();
                let drag = if over { 1.0 - wishes.stickiness * (1.0 - tune::FRICTION) } else { 1.0 };
                return free(stick, dt, desk, share * ramp * drag);
            }
        }
        self.glide_on(time_us)
    }

    /// Jumps the rest of the way at once, as before a click.
    pub(crate) fn finish(&mut self) -> Option<Vec2> {
        self.glide.take().map(|g| g.to)
    }

    /// Something else moves the pointer now.
    pub(crate) fn stop(&mut self) {
        *self = Self { tilt_before: self.tilt_before, trail: self.trail, ..Self::default() };
        if self.tilt_before >= moving::STICK_DEAD {
            self.push = Push::Over;
        }
    }

    /// The thing the pointer holds on to, while the stick is in use.
    pub(crate) fn aim(&self, time_us: u64) -> Option<Area> {
        let shown = time_us.saturating_sub(self.moved_us) < 900_000;
        self.on.filter(|_| shown).map(|t| t.area)
    }

    /// A click tells what the flicks before it were for.
    pub(crate) fn clicked(&mut self, at: Vec2, time_us: u64, desk: &Desk<'_>, habits: &mut Habits) {
        if let Some(trail) = self.trail.take()
            && time_us.saturating_sub(trail.last_us) < habit::TOGETHER_US
        {
            // The last flick was certainly meant for this. The first one most
            // likely was too, unless they changed their mind on the way.
            habits.learn(trail.latest, at, 1.0);
            if trail.flicks > 1 {
                habits.learn(trail.first, at, 0.5);
            }
        }
        if let Some(target) = smallest(desk, at) {
            habits.clicked(desk.program, target.mark);
        }
    }

    /// Follows a push until its strength is known, then answers it.
    fn rise(
        &mut self,
        mut rising: Rising,
        stick: Vec2,
        time_us: u64,
        desk: &Desk<'_>,
        wishes: &Preferences,
        habits: &mut Habits,
    ) -> Option<Steer> {
        let tilt = stick.length();
        let ago = |then: u64| time_us.saturating_sub(then);
        // The latest that is far enough back, or the start of the push.
        let [first, .., last] = rising.before;
        let (was, when) =
            rising.before.into_iter().rev().find(|(_, t)| ago(*t) >= tune::SPEED_OVER_US).unwrap_or(first);
        let took = ago(when).max(tune::SPEED_OVER_US) as f32 / 1_000_000.0;
        rising.speed = rising.speed.max((tilt - was) / took);
        if ago(last.1) >= tune::SPEED_OVER_US / 3 {
            rising.before.rotate_left(1);
            rising.before[3] = (tilt, time_us);
        }
        if tilt > rising.most.length() + 0.01 {
            (rising.most, rising.most_us) = (stick, time_us);
        }
        let most = rising.most.length();
        let falls = tilt < most - tune::FALLS;
        let waited_us = time_us.saturating_sub(rising.since_us);
        let settled = time_us.saturating_sub(rising.most_us) >= tune::STALLED_US;
        if !(falls || settled || most >= tune::RIM || waited_us >= tune::JUDGE_AFTER_US) {
            self.push = Push::Rising(rising);
            return None;
        }

        let clear =
            most >= clear_push(wishes) || (falls && most >= between(tune::CLEAR_FLICK, wishes.stickiness));
        if !clear && !desk.targets.is_empty() {
            self.push = if falls { Push::Over } else { Push::Fine(rising) };
            return None;
        }
        let straight = rising.most.y.abs() / most.max(f32::EPSILON) >= tune::SWIPE_STRAIGHT;
        if most >= tune::RIM {
            let needs = habits.swipe_speed() * wishes.swipe_speed;
            if wishes.swipes && straight && rising.speed >= needs {
                self.push = Push::Over;
                self.glide = None;
                return Some(Steer::Swipe(rising.most.y < 0.0, rising.speed));
            }
            // One that nearly was a very fast flick may have been meant as one,
            // so it says nothing about ordinary pushes.
            if !(straight && rising.speed >= needs * 0.85) {
                habits.pushed(rising.speed);
            }
        }
        if desk.targets.is_empty() {
            self.push = Push::Free { since_us: rising.since_us };
            return None;
        }
        self.jump(rising, time_us, desk, wishes, habits);
        None
    }

    /// Goes to what a push is most likely meant for.
    fn jump(
        &mut self,
        push: Rising,
        time_us: u64,
        desk: &Desk<'_>,
        wishes: &Preferences,
        habits: &mut Habits,
    ) {
        // The next jump starts from where a running one is going.
        let from = self.glide.map_or(desk.pointer, |g| g.to);
        self.go_on_from(from, push.most, push.speed, time_us, desk, wishes, habits);
        let share = Strength { stick: push.most, speed: push.speed }.share();
        let target = self.choose(from, push.most, share, desk, wishes, habits);
        if let Some(target) = target {
            self.go(target, time_us, desk);
        }
        self.push = Push::Held(Held {
            from,
            share,
            most: push.most.length(),
            chosen: push.most,
            target,
            steady: push.most,
            steady_us: time_us,
            rim_us: None,
        });
    }

    /// Keeps track of flicks that follow each other.
    #[allow(clippy::too_many_arguments)]
    fn go_on_from(
        &mut self,
        from: Vec2,
        stick: Vec2,
        speed: f32,
        time_us: u64,
        desk: &Desk<'_>,
        wishes: &Preferences,
        habits: &mut Habits,
    ) {
        let share = Strength { stick, speed }.share();
        let start = Start { from, toward: stick, wanted: meant::reach(share, desk, wishes), share };
        if let Some(trail) = &mut self.trail
            && time_us.saturating_sub(trail.last_us) < habit::NOT_THIS_US
        {
            // Off again at once: the last one was not it.
            if let Some(wrong) = self.on {
                habits.not_this(desk.program, wrong.mark);
                if let Some(slot) = trail.passed.get_mut(trail.flicks as usize % 4) {
                    *slot = wrong.mark;
                }
            }
            trail.last_us = time_us;
            trail.latest = start;
            trail.flicks += 1;
            return;
        }
        self.trail = Some(Trail { first: start, latest: start, last_us: time_us, flicks: 1, passed: [0; 4] });
    }

    fn choose(
        &self,
        from: Vec2,
        stick: Vec2,
        share: f32,
        desk: &Desk<'_>,
        wishes: &Preferences,
        habits: &Habits,
    ) -> Option<Target> {
        let flick = meant::Flick {
            from,
            toward: habits.straighten(stick * (1.0 / stick.length().max(f32::EPSILON))),
            reach: meant::reach(share, desk, wishes) * habits.stretch(share),
        };
        let passed = self.trail.map(|t| t.passed).unwrap_or_default();
        meant::pick(&flick, &passed, desk, habits)
    }

    /// While a push is held, changing it changes the choice.
    fn hold(
        &mut self,
        mut held: Held,
        stick: Vec2,
        time_us: u64,
        desk: &Desk<'_>,
        wishes: &Preferences,
        habits: &Habits,
    ) {
        if stick.distance(held.steady) > tune::CHANGED * 0.6 {
            (held.steady, held.steady_us) = (stick, time_us);
        }
        let tilt = stick.length();
        if tilt >= tune::HELD_AT_RIM {
            let since = *held.rim_us.get_or_insert(time_us);
            // With nothing that way there is nothing to hold on to.
            let wait = if held.target.is_none() {
                60_000.0
            } else {
                between(tune::FREE_AFTER_US, wishes.stickiness)
            };
            if time_us.saturating_sub(since) as f32 >= wait {
                self.push = Push::Free { since_us: time_us };
                self.glide = None;
                return;
            }
        } else {
            held.rim_us = None;
        }
        let steady = time_us.saturating_sub(held.steady_us) >= tune::STEADY_US;
        // Easing off is how every push ends, so only a clear rest at a lower
        // place means "less far".
        if steady && tilt >= tune::CLEAR_PUSH.0 && stick.distance(held.chosen) >= tune::CHANGED {
            held.chosen = stick;
            // The speed is over, so now only the tilt says how much further.
            let share = held.share + (tilt - held.most) * tune::HELD_TILT;
            let better = self.choose(held.from, stick, share.clamp(0.0, 1.0), desk, wishes, habits);
            if let Some(target) = better.filter(|t| held.target.is_none_or(|old| old.mark != t.mark)) {
                held.target = Some(target);
                self.go(target, time_us, desk);
            }
        }
        self.push = Push::Held(held);
    }

    /// Slow and exact, and never off the thing the pointer is on.
    fn fine(
        &mut self,
        stick: Vec2,
        dt: f32,
        desk: &Desk<'_>,
        wishes: &Preferences,
        share: f32,
    ) -> Option<Steer> {
        self.glide = None;
        let live = (stick.length() - moving::STICK_DEAD) / (clear_push(wishes) - moving::STICK_DEAD);
        let speed = tune::FINE_SPEED * desk.screen.size().x * live.clamp(0.0, 1.0).powf(1.5) * share;
        let by = stick * (speed * dt / stick.length().max(f32::EPSILON));
        let on = holder(desk);
        self.on = on;
        let Some(on) = on else { return (by != Vec2::ZERO).then_some(Steer::By(by)) };
        let to = on.area.keep_inside(desk.pointer + by);
        (to != desk.pointer).then_some(Steer::To(to))
    }

    fn go(&mut self, target: Target, time_us: u64, desk: &Desk<'_>) {
        let from = self.trail.map_or(desk.pointer, |_| desk.pointer);
        self.on = Some(target);
        self.glide = Some(Glide { from, to: meant::landing(&target, from), since_us: time_us });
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

fn between((none, all): (f32, f32), share: f32) -> f32 {
    none + (all - none) * share.clamp(0.0, 1.0)
}

/// Stick travel that leaves a button.
fn clear_push(wishes: &Preferences) -> f32 {
    between(tune::CLEAR_PUSH, wishes.stickiness)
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

/// The smallest thing at this place.
fn smallest(desk: &Desk<'_>, at: Vec2) -> Option<Target> {
    let room = |t: &Target| t.area.size().x * t.area.size().y;
    desk.targets
        .iter()
        .filter(|t| t.kind != TargetKind::Scroll && t.area.contains(at))
        .min_by(|a, b| room(a).total_cmp(&room(b)))
        .copied()
}

/// The thing that holds the pointer now. Pages and other large things don't.
fn holder(desk: &Desk<'_>) -> Option<Target> {
    let screen = desk.screen.size();
    smallest(desk, desk.pointer).filter(|t| {
        let size = t.area.size();
        size.y <= screen.y * tune::HOLDS_UP_TO && (size.x <= screen.x * tune::HOLDS_UP_TO || size.y < 80.0)
    })
}

/// The nearest target when the stick is let go close to one.
fn settle(desk: &Desk<'_>, wishes: &Preferences) -> Option<Target> {
    if smallest(desk, desk.pointer).is_some() {
        return None;
    }
    let within = between(tune::SETTLE_WITHIN, wishes.stickiness) * desk.screen.size().x;
    desk.targets
        .iter()
        .filter(|t| t.kind != TargetKind::Scroll)
        .map(|t| (t.area.keep_inside(desk.pointer).distance(desk.pointer), t))
        .filter(|(far, _)| *far <= within)
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, t)| *t)
}

#[cfg(test)]
mod before;
#[cfg(test)]
mod measure;
#[cfg(test)]
mod tests;
