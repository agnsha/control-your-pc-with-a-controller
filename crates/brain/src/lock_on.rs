//! What the right stick does to the pointer.
//!
//! It is a plain, calm pointer first: a small push moves it a little, a full
//! push moves it fast, and nothing pulls at it on the way. Two things are
//! more than that, and both need a clear sign from the thumb:
//!
//! - **A flick.** Out quickly and let go at once. Of everything on the screen,
//!   the thing that fits the flick best is taken (see `meant`), and the pointer
//!   glides there.
//! - **Coming to rest right beside something.** The pointer takes the last few
//!   pixels by itself.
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

/// The stick is away from the middle.
#[derive(Clone, Copy, Debug)]
struct Push {
    since_us: u64,
    /// Where the pointer was when it began.
    from: Vec2,
    most: Vec2,
    most_us: u64,
    /// Fastest so far, in stick travel a second.
    speed: f32,
    /// Where the stick was a moment ago, the oldest first, to measure its
    /// speed. Controllers send between 100 and 1000 readings a second, so
    /// these are apart by time and not by readings.
    before: [(f32, u64); 4],
    /// Since when it is at the rim.
    rim_us: Option<u64>,
    /// It can still turn out to be a flick.
    young: bool,
}

#[derive(Clone, Copy, Debug, Default)]
enum Stick {
    #[default]
    Rests,
    Pushed(Push),
    /// Done, until the stick is let go.
    Over,
}

#[derive(Clone, Copy, Debug)]
struct Glide {
    from: Vec2,
    to: Vec2,
    since_us: u64,
    /// Went there on purpose, so arriving is felt.
    felt: bool,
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
    stick: Stick,
    glide: Option<Glide>,
    tilt_before: f32,
    trail: Option<Trail>,
    /// What a flick has put the pointer on, and when.
    on: Option<(Target, u64)>,
    /// A released stick swings back past the middle. Until then, small pushes
    /// are only that.
    echo_until_us: u64,
    /// Which way the stick was pushed last, and when it was let go.
    let_go: (Vec2, u64),
    /// Since when the stick rests after moving the pointer.
    rested_us: Option<u64>,
    /// When the arrows went to something.
    hopped_us: Option<u64>,
}

impl LockOn {
    /// `share` slows the movement; `jumps` is off while dragging or when the
    /// person switched locking on off.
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
        if !jumps && (self.glide.is_some() || self.trail.is_some() || self.on.is_some()) {
            let kept = self.stick;
            self.stop();
            self.stick = kept;
        }
        if let Stick::Rests = self.stick
            && tilt > moving::STICK_DEAD
        {
            // The push began one reading ago.
            let since_us = time_us.saturating_sub((dt * 1_000_000.0) as u64);
            self.stick = Stick::Pushed(Push {
                since_us,
                from: self.glide.map_or(desk.pointer, |g| g.to),
                most: stick,
                most_us: time_us,
                speed: 0.0,
                before: [(before, since_us); 4],
                rim_us: None,
                // Swinging back after a push is no flick the other way.
                young: jumps
                    && (stick.dot(self.let_go.0) >= 0.0
                        || time_us.saturating_sub(self.let_go.1) > tune::ECHO_US),
            });
        }
        match self.stick {
            Stick::Rests => self.settle(time_us, desk, wishes, jumps),
            Stick::Over => {
                if tilt <= moving::STICK_DEAD {
                    self.stick = Stick::Rests;
                    self.let_go.1 = time_us;
                }
            }
            Stick::Pushed(mut push) => {
                push.follow(stick, tilt, time_us);
                if tilt <= moving::STICK_DEAD {
                    self.let_go = (push.most, time_us);
                }
                self.stick = if tilt <= moving::STICK_DEAD { Stick::Rests } else { Stick::Pushed(push) };
                if push.young && jumps && tilt < push.most.length() * tune::FALLS_TO {
                    push.young = false;
                    // Swinging back, or tilted by a press.
                    let echo = push.since_us < self.echo_until_us && push.most.length() < tune::ECHO;
                    if push.is_flick(time_us) && !echo {
                        self.let_go = (push.most, time_us);
                        self.stick = if tilt <= moving::STICK_DEAD { Stick::Rests } else { Stick::Over };
                        self.echo_until_us = time_us + tune::ECHO_US;
                        self.rested_us = None;
                        let swipe = self.answer(push, time_us, desk, wishes, habits);
                        return swipe.or_else(|| self.glide_on(time_us));
                    }
                    if let Stick::Pushed(now) = &mut self.stick {
                        now.young = false;
                    }
                }
                let echo = time_us < self.echo_until_us && push.most.length() < tune::ECHO;
                if tilt > moving::STICK_DEAD && !echo {
                    self.glide = None;
                    self.on = None;
                    self.rested_us = Some(time_us);
                    return push.moves(stick, time_us, dt, desk, wishes, share);
                }
            }
        }
        self.glide_on(time_us)
    }

    /// The nearest thing on one side of the pointer.
    fn beside(side: Vec2, desk: &Desk<'_>) -> Option<Target> {
        let from = desk.pointer;
        let here = smallest(desk, from).map_or(Area { min: from, max: from }, |t| t.area);
        let across = Vec2::new(-side.y, side.x);
        let cost = |t: &Target| {
            let near = t.area.keep_inside(here.middle());
            let ahead = (near - here.middle()).dot(side)
                - here.size().dot(Vec2::new(side.x.abs(), side.y.abs())) / 2.0;
            let beside = (near - here.middle()).dot(across).abs();
            let on_that_side = (t.area.middle() - here.middle()).dot(side) > 2.0 && ahead > -4.0;
            on_that_side.then_some(ahead.max(0.0) + beside * tune::HOP_ACROSS)
        };
        let things = desk.targets.iter().filter(|t| t.kind != TargetKind::Scroll && t.area != here);
        things.filter_map(|t| cost(t).map(|c| (c, t))).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, t)| *t)
    }

    /// Is there something on that side? Not while in a text.
    pub(crate) fn can_hop(&self, side: Vec2, desk: &Desk<'_>) -> bool {
        let in_text = smallest(desk, desk.pointer).is_some_and(|t| t.kind == TargetKind::Text);
        let going = self.glide.is_some() && self.on.is_some();
        (going || !in_text || self.on.is_some()) && Self::beside(side, desk).is_some()
    }

    /// Did the arrows go somewhere a moment ago?
    pub(crate) fn has_hopped(&self, time_us: u64) -> bool {
        self.hopped_us.is_some_and(|at| time_us.saturating_sub(at) < tune::HOPPED_US)
    }

    /// Goes to the next thing on one side.
    pub(crate) fn hop(&mut self, side: Vec2, time_us: u64, desk: &Desk<'_>) {
        // From where it is going, not from half way there.
        let pointer = self.glide.map_or(desk.pointer, |g| g.to);
        let Some(target) = Self::beside(side, &Desk { pointer, ..*desk }) else { return };
        self.go_to(target, time_us, desk);
        self.hopped_us = Some(time_us);
    }

    /// Glides to this, whatever the stick did before.
    pub(crate) fn go_to(&mut self, target: Target, time_us: u64, desk: &Desk<'_>) {
        let pointer = self.glide.map_or(desk.pointer, |g| g.to);
        self.stop();
        self.trail = None;
        self.on = Some((target, time_us));
        // Pressing the stick often tilts it a little, which means nothing.
        self.echo_until_us = time_us + tune::ECHO_US;
        let to = meant::landing(&target, pointer);
        self.glide = Some(Glide { from: desk.pointer, to, since_us: time_us, felt: true });
    }

    /// Jumps the rest of the way at once, as before a click.
    pub(crate) fn finish(&mut self) -> Option<Vec2> {
        self.glide.take().map(|g| g.to)
    }

    /// Something else moves the pointer now.
    pub(crate) fn stop(&mut self) {
        *self = Self { tilt_before: self.tilt_before, trail: self.trail, ..Self::default() };
        if self.tilt_before > moving::STICK_DEAD {
            self.stick = Stick::Over;
        }
    }

    /// The thing that a flick has just gone to.
    pub(crate) fn aim(&self, time_us: u64) -> Option<Area> {
        self.on.filter(|(_, since)| time_us.saturating_sub(*since) < tune::SHOWN_US).map(|(t, _)| t.area)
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
            habits.reached(desk.program, trail.flicks);
        }
        if let Some(target) = smallest(desk, at) {
            habits.clicked(desk, &target);
        }
    }

    /// Goes to what a flick is most likely meant for.
    fn answer(
        &mut self,
        push: Push,
        time_us: u64,
        desk: &Desk<'_>,
        wishes: &Preferences,
        habits: &mut Habits,
    ) -> Option<Steer> {
        let most = push.most;
        if wishes.swipes && most.length() >= tune::RIM {
            let straight = most.y.abs() / most.length() >= tune::SWIPE_STRAIGHT;
            let needs = habits.swipe_speed() * wishes.swipe_speed;
            if straight && push.speed >= needs {
                self.glide = None;
                return Some(Steer::Swipe(most.y < 0.0, push.speed));
            }
            // One that nearly was a very fast flick may have been meant as
            // one, so it says nothing about ordinary flicks.
            if !(straight && push.speed >= needs * 0.85) {
                habits.pushed(push.speed);
            }
        }
        let share = Strength { stick: most, speed: push.speed }.share();
        let start = Start { from: push.from, toward: most, wanted: meant::reach(share, desk, wishes), share };
        self.go_on(start, time_us, desk, habits);
        let flick = meant::Flick {
            from: push.from,
            toward: habits.straighten(most * (1.0 / most.length().max(f32::EPSILON))),
            reach: start.wanted * habits.stretch(share),
        };
        let passed = self.trail.map(|t| t.passed).unwrap_or_default();
        let target = meant::pick(&flick, &passed, desk, &habits.likely(desk), habits.off());
        self.on = target.map(|target| (target, time_us));
        let to = target.map_or_else(
            || {
                let step = flick.reach.min(tune::STEP * desk.screen.size().x);
                desk.screen.keep_inside(push.from + flick.toward * step)
            },
            |target| meant::landing(&target, push.from),
        );
        self.glide = Some(Glide { from: desk.pointer, to, since_us: time_us, felt: target.is_some() });
        None
    }

    /// Keeps track of flicks that follow each other.
    fn go_on(&mut self, start: Start, time_us: u64, desk: &Desk<'_>, habits: &mut Habits) {
        if let Some(trail) = &mut self.trail
            && time_us.saturating_sub(trail.last_us) < habit::NOT_THIS_US
        {
            // Off again at once: the last one was not it.
            if let Some((wrong, _)) = self.on {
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

    /// Takes the last few pixels to something that the pointer has come to
    /// rest beside.
    fn settle(&mut self, time_us: u64, desk: &Desk<'_>, wishes: &Preferences, jumps: bool) {
        let due = |since: &mut u64| time_us.saturating_sub(*since) >= tune::SETTLE_AFTER_US;
        if self.rested_us.take_if(due).is_none() || !jumps || smallest(desk, desk.pointer).is_some() {
            return;
        }
        let within = tune::SETTLE_WITHIN * wishes.magnet * desk.screen.size().x;
        let near = desk
            .targets
            .iter()
            .filter(|t| t.kind != TargetKind::Scroll)
            .map(|t| (t.area.keep_inside(desk.pointer).distance(desk.pointer), t))
            .filter(|(far, _)| *far <= within)
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, target)) = near {
            // Just inside, and not to its middle: the smallest help there is.
            let size = target.area.size();
            let inset = Vec2::new((size.x * 0.25).min(5.0), (size.y * 0.25).min(5.0));
            let inner = Area { min: target.area.min + inset, max: target.area.max - inset };
            let to = inner.keep_inside(desk.pointer);
            self.glide = Some(Glide { from: desk.pointer, to, since_us: time_us, felt: false });
        }
    }

    fn glide_on(&mut self, time_us: u64) -> Option<Steer> {
        let glide = self.glide?;
        let done = time_us.saturating_sub(glide.since_us) as f32 / tune::GLIDE_US as f32;
        if done >= 1.0 {
            self.glide = None;
            return Some(if glide.felt { Steer::Landed(glide.to) } else { Steer::To(glide.to) });
        }
        // Fast at first and gentle at the end.
        let left = 1.0 - done;
        Some(Steer::To(glide.from.lerp(glide.to, 1.0 - left * left * left)))
    }
}

impl Push {
    /// Takes in one reading of the stick.
    fn follow(&mut self, stick: Vec2, tilt: f32, time_us: u64) {
        let ago = |then: u64| time_us.saturating_sub(then);
        // The latest that is far enough back, or the start of the push.
        let [first, .., last] = self.before;
        let (was, when) =
            self.before.into_iter().rev().find(|(_, t)| ago(*t) >= tune::SPEED_OVER_US).unwrap_or(first);
        let took = ago(when).max(tune::SPEED_OVER_US) as f32 / 1_000_000.0;
        self.speed = self.speed.max((tilt - was) / took);
        if ago(last.1) >= tune::SPEED_OVER_US / 3 {
            self.before.rotate_left(1);
            self.before[3] = (tilt, time_us);
        }
        if tilt > self.most.length() {
            (self.most, self.most_us) = (stick, time_us);
        }
        self.rim_us = if tilt >= tune::HELD_AT_RIM { self.rim_us.or(Some(time_us)) } else { None };
        self.young &= ago(self.since_us) as f32 <= tune::FLICK_US.1;
    }

    /// Out quickly and over at once, however far. A stick that is being
    /// steered with is not over. The lighter it is, the shorter it has to be,
    /// because exact steering is light too.
    fn is_flick(&self, time_us: u64) -> bool {
        let most = self.most.length();
        let (light, full) = tune::FLICK_US;
        let share = ((most - tune::FLICK_TILT) / (tune::RIM - tune::FLICK_TILT)).clamp(0.0, 1.0);
        most >= tune::FLICK_TILT
            && self.speed >= tune::FLICK_SPEED * most
            && time_us.saturating_sub(self.since_us) as f32 <= light + (full - light) * share
    }

    /// Plain movement: small pushes are slow, big ones fast, and it takes a
    /// moment to get going, so that a nudge stays a nudge.
    fn moves(
        &self,
        stick: Vec2,
        time_us: u64,
        dt: f32,
        desk: &Desk<'_>,
        wishes: &Preferences,
        share: f32,
    ) -> Option<Steer> {
        let since = |then: u64| time_us.saturating_sub(then) as f32;
        let soft = |t: f32| {
            let t = t.clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };
        let gets_going =
            tune::STARTS_AT + (1.0 - tune::STARTS_AT) * soft(since(self.since_us) / tune::STARTS_US);
        // Only a stick that is held at its rim goes on getting faster.
        let hurry = self.rim_us.map_or(0.0, |t| soft((since(t) - tune::HURRY_AFTER_US) / tune::HURRY_US));
        let hurry = 1.0 + (tune::HURRY - 1.0) * hurry;
        // Only with a lot of magnet, things slow the pointer down a little.
        let drag = (wishes.magnet - 0.5).max(0.0) * tune::DRAG;
        let drag = if drag > 0.0 && holder(desk).is_some() { 1.0 - drag } else { 1.0 };
        let by = bend(stick, moving::STICK_DEAD, moving::STICK_CURVE)
            * (moving::POINTER_SPEED * desk.screen.size().x * dt * share * gets_going * hurry * drag);
        (by != Vec2::ZERO).then_some(Steer::By(by))
    }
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
pub(crate) fn smallest(desk: &Desk<'_>, at: Vec2) -> Option<Target> {
    let room = |t: &Target| t.area.size().x * t.area.size().y;
    desk.targets
        .iter()
        .filter(|t| t.kind != TargetKind::Scroll && t.area.contains(at))
        .min_by(|a, b| room(a).total_cmp(&room(b)))
        .copied()
}

/// The thing the pointer is on. Pages and other large things don't count.
fn holder(desk: &Desk<'_>) -> Option<Target> {
    let screen = desk.screen.size();
    smallest(desk, desk.pointer).filter(|t| {
        let size = t.area.size();
        size.y <= screen.y * tune::HOLDS_UP_TO && size.x <= screen.x * tune::HOLDS_UP_TO
    })
}

#[cfg(test)]
mod measure;
#[cfg(test)]
mod tests;
