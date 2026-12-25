//! Works out which key is meant, from a pointer, a finger or a stick.

use keys::{Half, Key};
use model::Vec2;
use model::tuning::{guess, typing as tune};
use words::LETTERS;

/// The key a free pointer is on.
///
/// The highlight is the promise: whatever this returns is what gets typed.
/// Likely letters reach a little further than unlikely ones, but a pointer
/// near the middle of a key always means that key.
pub(crate) fn hovered(at: Vec2, was: Option<Key>, next: Option<&[f32; LETTERS]>) -> Key {
    let nearest = keys::nearest(at);
    if nearest.center().distance(at) <= guess::PRESS_CERTAIN {
        return nearest;
    }
    let even = 1.0 / LETTERS as f32;
    let cost = |key: Key| {
        let reach = key.center().distance(at) - if was == Some(key) { tune::HOVER_STICKINESS } else { 0.0 };
        let far = reach.max(0.0) / guess::PRESS_SPREAD;
        let likely = next.and_then(|n| n.get(letter_number(key)?).copied()).unwrap_or(even);
        far * far / 2.0 - likely.max(f32::MIN_POSITIVE).ln()
    };
    Key::all()
        .filter(|k| k.center().distance(at) <= 1.0)
        .min_by(|a, b| cost(*a).total_cmp(&cost(*b)))
        .unwrap_or(nearest)
}

fn letter_number(key: Key) -> Option<usize> {
    let letter = key.types(keys::Layer::Letters);
    letter.is_ascii_lowercase().then(|| usize::from(letter as u8 - b'a'))
}

/// The key a stick points at, on its own half of the keyboard.
pub(crate) fn pointed(half: Half, stick: Vec2, was: Key) -> Key {
    let tilt = stick.length();
    if tilt < tune::STICK_DEAD || !stick.is_finite() {
        return keys::home(half);
    }
    let live = ((tilt - tune::STICK_DEAD) / (1.0 - tune::STICK_DEAD)).min(1.0);
    let push = stick * (live / tilt * tune::STICK_REACH);
    // Two keys to each side of home, one row up and one down.
    let aimed =
        keys::home(half).on_grid() + Vec2::new(push.x.clamp(-1.0, 1.0) * 2.0, push.y.clamp(-1.0, 1.0));
    let nearest = keys::nearest_on_grid(half, aimed);
    let gain = was.on_grid().distance(aimed) - nearest.on_grid().distance(aimed);
    if was.half() == half && gain < tune::STICK_STICKINESS { was } else { nearest }
}

/// Where a finger on the touchpad points, on the keyboard.
pub(crate) fn touched(at: Vec2) -> Vec2 {
    let edge = tune::TOUCH_MARGIN;
    keys::keep_inside(Vec2::new(
        at.x * (keys::WIDTH + 2.0 * edge) - edge,
        at.y * (keys::HEIGHT + 2.0 * edge) - edge,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(c: char) -> Key {
        Key::for_char(c).unwrap()
    }

    #[test]
    fn every_key_can_be_reached_with_its_stick() {
        for half in [Half::Left, Half::Right] {
            let mut reached = std::collections::HashSet::new();
            for degrees in 0..360 {
                for tilt in 0..=20 {
                    let angle = (degrees as f32).to_radians();
                    let stick = Vec2::new(angle.cos(), angle.sin()) * (tilt as f32 / 20.0);
                    reached.insert(pointed(half, stick, keys::home(half)));
                }
            }
            assert_eq!(reached.len(), 15, "{half:?}");
        }
    }

    #[test]
    fn a_stick_that_is_let_go_rests_on_the_home_key() {
        assert_eq!(pointed(Half::Left, Vec2::new(0.05, 0.1), key('q')), key('d'));
        assert_eq!(pointed(Half::Right, Vec2::ZERO, key('p')), key('k'));
        assert_eq!(pointed(Half::Right, Vec2::new(f32::NAN, 0.0), key('p')), key('k'));
    }

    #[test]
    fn a_wobbling_thumb_does_not_flicker_between_keys() {
        // Halfway between F and G.
        let mut now = key('f');
        let mut changes = 0;
        for i in 0..100 {
            let wobble = if i % 2 == 0 { 0.02 } else { -0.02 };
            let next = pointed(Half::Left, Vec2::new(0.64 + wobble, 0.0), now);
            changes += u32::from(next != now);
            now = next;
        }
        assert!(changes <= 1, "{changes} changes");
    }

    #[test]
    fn a_pointer_in_the_middle_of_a_key_always_means_that_key() {
        let mut next = [0.001; LETTERS];
        next[usize::from(b'e' - b'a')] = 0.975;
        let on_w = key('w').center() + Vec2::new(0.3, 0.0);
        assert_eq!(hovered(on_w, None, Some(&next)), key('w'));
    }

    #[test]
    fn near_a_border_the_likelier_letter_wins() {
        let mut next = [0.02; LETTERS];
        next[usize::from(b'e' - b'a')] = 0.5;
        let just_on_w = key('w').center() + Vec2::new(0.45, 0.0);
        assert_eq!(hovered(just_on_w, None, None), key('w'));
        assert_eq!(hovered(just_on_w, None, Some(&next)), key('e'));
    }

    #[test]
    fn a_pointer_far_outside_still_finds_a_key() {
        assert_eq!(hovered(Vec2::new(-9.0, -9.0), None, None), key('q'));
    }

    #[test]
    fn the_touchpad_covers_the_whole_keyboard() {
        assert_eq!(touched(Vec2::new(0.0, 0.0)), Vec2::ZERO);
        assert_eq!(touched(Vec2::new(1.0, 1.0)), Vec2::new(keys::WIDTH, keys::HEIGHT));
        assert_eq!(touched(Vec2::new(0.5, 0.5)), keys::middle());
    }

    #[test]
    fn without_a_guess_the_border_is_halfway_and_sticks_a_little() {
        let border = (key('w').center() + key('e').center()) * 0.5;
        let nudge = |by: f32| border + Vec2::new(by, 0.0);
        assert_eq!(hovered(nudge(-0.01), None, None), key('w'));
        assert_eq!(hovered(nudge(0.01), None, None), key('e'));
        assert_eq!(hovered(nudge(0.02), Some(key('w')), None), key('w'), "stays");
        assert_eq!(hovered(nudge(0.06), Some(key('w')), None), key('e'), "moves on");
    }

    #[test]
    fn a_likely_letter_reaches_only_a_little_further() {
        let mut next = [0.02; LETTERS];
        next[usize::from(b'e' - b'a')] = 0.5;
        // ln(0.5 / 0.02) = 3.2 against distances measured in half keys.
        let towards_e = |x: f32| key('w').center() + Vec2::new(x, 0.0);
        assert_eq!(hovered(towards_e(0.34), None, Some(&next)), key('e'));
        let mut mild = [0.038; LETTERS];
        mild[usize::from(b'e' - b'a')] = 0.05;
        assert_eq!(hovered(towards_e(0.40), None, Some(&mild)), key('w'));
        assert_eq!(hovered(towards_e(0.46), None, Some(&mild)), key('e'));
    }

    #[test]
    fn half_a_push_picks_the_key_between() {
        let pick = |x: f32, y: f32| pointed(Half::Right, Vec2::new(x, y), key('k'));
        assert_eq!(pick(0.55, 0.0), key('l'));
        assert_eq!(pick(1.0, 0.0), key('\''));
        assert_eq!(pick(-0.55, 0.0), key('j'));
        assert_eq!(pick(0.0, -1.0), key('i'));
        assert_eq!(pick(0.0, 1.0), key(','));
        assert_eq!(pick(0.25, 0.0), key('k'));
    }
}
