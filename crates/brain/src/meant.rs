//! Which of the things on the screen a flick is meant for.
//!
//! Every thing gets a cost, and the cheapest wins. A cost is made of parts
//! that add up, so it can always be said why something was chosen:
//!
//! - how far it is off the direction of the stick,
//! - how much nearer or further it is than the strength of the push asks for,
//! - whether it is in the window in front, a whole page, or very small,
//! - and how likely this person wants it at all (see `habits`).
//!
//! The first two are measured in "spreads", how far off this hand usually is,
//! so the sum is the logarithm of a likelihood. A steady hand gets what it
//! points at; a shaky one gets more help from what is usual.

use crate::habits::turn_between;
use crate::{Desk, Preferences};
use model::tuning::lock_on as tune;
use model::{Target, TargetKind, Vec2};

/// How strong a push is.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Strength {
    pub(crate) stick: Vec2,
    /// Stick travel a second at its fastest.
    pub(crate) speed: f32,
}

impl Strength {
    /// From 0, the lightest, to 1. Both how far and how fast count, all the
    /// way through.
    pub(crate) fn share(self) -> f32 {
        let (light, full) = tune::TILTS;
        let tilt = (self.stick.length() - light) / (full - light);
        let (slow, fast) = tune::SPEEDS;
        let speed = (self.speed.max(slow) / slow).ln() / (fast / slow).ln();
        tilt.clamp(0.0, 1.0) * (1.0 - tune::SPEED_SHARE) + speed.clamp(0.0, 1.0) * tune::SPEED_SHARE
    }
}

/// Pixels that a push asks for. Equal steps in strength multiply it, because
/// that is how people judge distances.
pub(crate) fn reach(share: f32, desk: &Desk<'_>, wishes: &Preferences) -> f32 {
    let (least, most) = tune::REACH;
    desk.screen.size().x * least * (most / least).powf(share) * wishes.reach
}

/// A flick, as it was most likely meant.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Flick {
    pub(crate) from: Vec2,
    /// One long.
    pub(crate) toward: Vec2,
    /// Pixels.
    pub(crate) reach: f32,
}

/// The cheapest target, or `None` when there is nothing that way. `likely` and
/// `off` are what [`crate::Habits`] knows about this person.
pub(crate) fn pick(
    flick: &Flick,
    passed: &[u64],
    desk: &Desk<'_>,
    likely: &[f32],
    off: Vec2,
) -> Option<Target> {
    desk.targets
        .iter()
        .zip(likely)
        .filter_map(|(t, likely)| {
            let again = if passed.contains(&t.mark) { tune::PASSED_COSTS } else { 0.0 };
            cost(t, flick, desk, off).map(|cost| (cost + again - tune::HABIT * likely, t))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, t)| *t)
}

fn cost(target: &Target, flick: &Flick, desk: &Desk<'_>, hand: Vec2) -> Option<f32> {
    if target.area.contains(flick.from) {
        return None;
    }
    let at = landing(target, flick.from);
    let way = at - flick.from;
    let far = way.length();
    let zoom = (desk.screen.size().x / 1920.0).max(0.5);
    let near = tune::NEAR * zoom;
    if far < 1.0 || far > flick.reach * tune::FURTHEST + near {
        return None;
    }
    // People look at any part of a big thing, so with those they are further
    // off its middle. Being off by a lot is also less telling there.
    let size = target.area.size();
    let across = (size.x * way.y.abs() + size.y * way.x.abs()) / far;
    let along = (size.x * way.x.abs() + size.y * way.y.abs()) / far;
    let part = tune::PART;
    let off = turn_between(flick.toward, way).abs();
    let loose = (across * part / far).atan();
    if off - loose > tune::ANGLE_LIMIT {
        return None;
    }
    let mut cost = unlikely(off, hand.x, loose);
    let off = ((far + near) / (flick.reach + near)).ln();
    cost += unlikely(off, hand.y, along * part / (far + near));
    if !target.in_front {
        cost += tune::BEHIND_COSTS;
    }
    if target.kind == TargetKind::Scroll {
        cost += tune::SCROLL_COSTS;
    }
    let small = size.x.min(size.y).max(1.0) / (tune::USUAL_SIZE * zoom);
    Some(cost + (-small.min(1.0).log2() * tune::SMALL_COSTS).min(1.0))
}

/// What it costs to be this far off, when both the hand and the thing itself
/// allow for some of it. The logarithm of a bell curve, less a constant.
fn unlikely(off: f32, hand: f32, thing: f32) -> f32 {
    let spread = hand.hypot(thing);
    (off / spread).powi(2) / 2.0 + (spread / hand).ln()
}

/// Where on a target to land.
pub(crate) fn landing(target: &Target, from: Vec2) -> Vec2 {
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

#[cfg(test)]
mod tests {
    use super::*;
    use model::Area;

    const SCREEN: Area = Area::new(0.0, 0.0, 1920.0, 1080.0);

    fn at(x: f32, y: f32) -> Target {
        Target {
            mark: x.to_bits().into(),
            ..Target::new(Area::new(x - 40.0, y - 15.0, x + 40.0, y + 15.0), TargetKind::Click)
        }
    }

    #[test]
    fn a_thing_that_was_just_left_is_chosen_last_among_equals() {
        let targets = [at(500.0, 470.0), at(501.0, 530.0)];
        let desk = Desk { pointer: Vec2::new(300.0, 500.0), screen: SCREEN, targets: &targets, program: 0 };
        let flick = Flick { from: desk.pointer, toward: Vec2::new(1.0, 0.0), reach: 200.0 };
        for (left, wanted) in [(0, 1), (1, 0)] {
            let marks: Vec<u64> = targets.iter().map(|t| t.mark).collect();
            let chosen = pick(
                &flick,
                &marks[left..=left],
                &desk,
                &[0.0; 2],
                Vec2::new(tune::ANGLE_SPREAD, tune::REACH_SPREAD),
            );
            assert_eq!(chosen.map(|t| t.mark), Some(marks[wanted]));
        }
    }

    #[test]
    fn the_sensitivity_slider_multiplies_how_far_a_push_goes() {
        let desk = Desk { pointer: Vec2::ZERO, screen: SCREEN, targets: &[], program: 0 };
        let with = |by| reach(0.4, &desk, &Preferences { reach: by, ..Preferences::default() });
        assert!((with(1.5) / with(1.0) - 1.5).abs() < 0.001);
        assert!((with(0.5) / with(1.0) - 0.5).abs() < 0.001);
    }

    #[test]
    fn strength_grows_evenly_from_the_lightest_to_the_hardest() {
        let share = |tilt: f32, speed| Strength { stick: Vec2::new(tilt, 0.0), speed }.share();
        let ((light, full), (slow, fast)) = (tune::TILTS, tune::SPEEDS);
        assert!(share(light, slow).abs() < 0.001);
        assert!((share(full, fast) - 1.0).abs() < 0.001);
        let middle = share(light, (slow * fast).sqrt());
        assert!((middle - tune::SPEED_SHARE / 2.0).abs() < 0.001, "{middle}");
    }
}
