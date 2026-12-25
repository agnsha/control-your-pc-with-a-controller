//! Moving around the PC, and the quick actions while L1 is held.

use crate::lock_on::{LockOn, Steer, bend};
use crate::repeat::Repeat;
use crate::{Desk, Preferences};
use model::tuning::{moving as tune, typing};
use model::{Action, Button, ButtonSet, Feel, PadRecord, PcKey, Touch, Vec2};

/// One reading, with what changed since the last one worked out.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Moment<'a> {
    pub(crate) record: &'a PadRecord,
    /// Seconds since the last reading; zero after a gap.
    pub(crate) dt: f32,
    /// How far the pad was tilted, in degrees.
    pub(crate) tilted: Vec2,
    pub(crate) pressed: ButtonSet,
    pub(crate) let_go: ButtonSet,
    /// The right trigger or bottom button went down or up.
    pub(crate) press: Option<bool>,
    /// The left trigger went down.
    pub(crate) left_pressed: bool,
    pub(crate) left_down: bool,
    pub(crate) calm: bool,
    pub(crate) has_gyro: bool,
}

/// Presses a key while others are held.
pub(crate) fn chord(held: &[PcKey], key: PcKey, out: &mut Vec<Action>) {
    out.extend(held.iter().map(|k| Action::Down(*k)));
    out.extend([Action::Down(key), Action::Up(key)]);
    out.extend(held.iter().rev().map(|k| Action::Up(*k)));
}

/// The D-pad as arrow keys, repeating while held.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Arrows(Repeat<PcKey>);

impl Arrows {
    pub(crate) fn step(&mut self, record: &PadRecord, out: &mut Vec<Action>) {
        if let Some(key) =
            self.0.step(arrow(record), record.time_us, tune::REPEAT_AFTER_US, tune::REPEAT_EVERY_US)
        {
            chord(&[], key, out);
        }
    }
}

fn arrow(record: &PadRecord) -> Option<PcKey> {
    [
        (Button::Up, PcKey::Up),
        (Button::Down, PcKey::Down),
        (Button::DpadLeft, PcKey::Left),
        (Button::DpadRight, PcKey::Right),
    ]
    .into_iter()
    .find_map(|(button, key)| record.buttons.has(button).then_some(key))
}

/// Everything that is only true while moving around.
#[derive(Clone, Debug, Default)]
pub(crate) struct Moving {
    lock: LockOn,
    arrows: Arrows,
    /// When the right button went down, until it has done its work.
    esc_since_us: Option<u64>,
    fingers: [Option<Touch>; 2],
    clicks: Clicks,
}

/// Which mouse buttons are down, and what holds each of them. Two things can
/// hold the same one, such as the trigger and the touchpad.
#[derive(Clone, Copy, Debug, Default)]
struct Clicks([Option<PcKey>; 4]);

#[derive(Clone, Copy, Debug)]
enum Holder {
    Trigger,
    Touchpad,
    LeftButton,
    LeftStick,
}

impl Clicks {
    fn set(&mut self, holder: Holder, key: Option<PcKey>, out: &mut Vec<Action>) {
        let Some(place) = self.0.get_mut(holder as usize) else { return };
        let was = std::mem::replace(place, key);
        if was == key {
            return;
        }
        let holders = |key| self.0.iter().filter(|k| **k == key).count();
        if was.is_some() && holders(was) == 0 {
            out.extend(was.map(Action::Up));
        }
        if key.is_some() && holders(key) == 1 {
            out.extend(key.map(Action::Down));
        }
    }

    fn any(&self) -> bool {
        self.0.iter().any(Option::is_some)
    }
}

impl Moving {
    pub(crate) fn step(
        &mut self,
        now: &Moment<'_>,
        desk: &Desk<'_>,
        wishes: &Preferences,
        out: &mut Vec<Action>,
    ) {
        self.point(now, desk, wishes, out);
        self.touch(now, desk, out);
        self.click(now, out);

        let scroll = bend(now.record.left_stick, tune::STICK_DEAD, tune::STICK_CURVE)
            * (tune::SCROLL_SPEED * wishes.scroll_speed * now.dt);
        if scroll != Vec2::ZERO {
            out.push(Action::Scroll(scroll));
        }
        self.arrows.step(now.record, out);
        if now.pressed.has(Button::R1) {
            chord(&[], PcKey::Enter, out);
        }
        self.escape_or_back(now, out);
    }

    fn point(&mut self, now: &Moment<'_>, desk: &Desk<'_>, wishes: &Preferences, out: &mut Vec<Action>) {
        if now.pressed.has(Button::RightStick) {
            self.lock.stop();
            out.push(Action::MoveTo(desk.screen.middle()));
            return;
        }
        if now.has_gyro && now.left_down {
            let calm = if now.calm { typing::STEADY_SHARE } else { 1.0 };
            let by = now.tilted * (desk.screen.size().x / tune::TILT_ACROSS * calm);
            if by.is_finite() && by != Vec2::ZERO {
                self.lock.stop();
                out.push(Action::MoveBy(by));
            }
        }
        let slowed = if now.left_down && !now.has_gyro { tune::SLOWED } else { 1.0 };
        let share = wishes.pointer_speed * slowed;
        // While something is dragged, or aimed at exactly, nothing may jump.
        let jumps = wishes.lock_on && !self.clicks.any() && !now.left_down;
        match self.lock.step(now.record.right_stick, now.record.time_us, now.dt, desk, share, jumps) {
            Some(Steer::To(at)) => out.push(Action::MoveTo(at)),
            Some(Steer::Landed(at)) => out.extend([Action::MoveTo(at), Action::Feel(Feel::Tick)]),
            Some(Steer::By(by)) => out.push(Action::MoveBy(by)),
            None => {}
        }
    }

    fn click(&mut self, now: &Moment<'_>, out: &mut Vec<Action>) {
        let holders = [
            (Holder::Trigger, now.press, PcKey::MouseLeft),
            (Holder::LeftButton, changed(now, Button::Left), PcKey::MouseRight),
            (Holder::LeftStick, changed(now, Button::LeftStick), PcKey::MouseMiddle),
        ];
        for (holder, change, key) in holders {
            let Some(down) = change else { continue };
            if down {
                // A click during a glide means the thing it is gliding to.
                out.extend(self.lock.finish().map(Action::MoveTo));
            }
            self.clicks.set(holder, down.then_some(key), out);
        }
    }

    /// The touchpad as on a laptop: one finger moves, two scroll.
    fn touch(&mut self, now: &Moment<'_>, desk: &Desk<'_>, out: &mut Vec<Action>) {
        let before = std::mem::replace(&mut self.fingers, now.record.touches);
        match (before, self.fingers) {
            ([Some(was), None], [Some(is), None]) | ([None, Some(was)], [None, Some(is)]) => {
                let by = (is.at - was.at) * (tune::TOUCH_ACROSS * desk.screen.size().x);
                // The pad is about twice as wide as it is high.
                let by = Vec2::new(by.x, by.y * 0.5);
                if by != Vec2::ZERO {
                    self.lock.stop();
                    out.push(Action::MoveBy(by));
                }
            }
            ([Some(a), Some(b)], [Some(c), Some(d)]) => {
                // Fingers push the page, so the wheel turns the other way.
                let by = ((c.at - a.at) + (d.at - b.at)) * (-0.5 * tune::TOUCH_SCROLL);
                if by != Vec2::ZERO {
                    out.push(Action::Scroll(by));
                }
            }
            _ => {}
        }
        if let Some(down) = changed(now, Button::Touchpad) {
            let both = self.fingers.iter().all(Option::is_some);
            let key = if both { PcKey::MouseRight } else { PcKey::MouseLeft };
            self.clicks.set(Holder::Touchpad, down.then_some(key), out);
        }
    }

    fn escape_or_back(&mut self, now: &Moment<'_>, out: &mut Vec<Action>) {
        if now.pressed.has(Button::Right) {
            self.esc_since_us = Some(now.record.time_us);
        }
        let Some(since_us) = self.esc_since_us else { return };
        if now.record.time_us.saturating_sub(since_us) >= tune::HOLD_FOR_BACK_US {
            self.esc_since_us = None;
            chord(&[], PcKey::Back, out);
        } else if now.let_go.has(Button::Right) {
            self.esc_since_us = None;
            chord(&[], PcKey::Escape, out);
        }
    }
}

/// Did this button go down or up just now?
fn changed(now: &Moment<'_>, button: Button) -> Option<bool> {
    let down = now.pressed.has(button);
    (down || now.let_go.has(button)).then_some(down)
}

/// The quick actions. Alt stays down between window switches, and leaving
/// lets go of it, which is what picks the window.
#[derive(Clone, Debug, Default)]
pub(crate) struct Quick {
    switching: bool,
    switch: Repeat<bool>,
    volume: Repeat<PcKey>,
    /// Which finger slides, and where it counted last.
    slid: Option<(usize, f32)>,
}

/// Share of the touchpad's width that is one volume step.
const VOLUME_SLIDE: f32 = 0.06;

impl Quick {
    pub(crate) fn step(&mut self, now: &Moment<'_>, out: &mut Vec<Action>) {
        let up_or_down = push_along(now.record.right_stick.y, now.record.right_stick.x)
            .map(|down| if down { PcKey::VolumeDown } else { PcKey::VolumeUp });
        if let Some(key) =
            self.volume.step(up_or_down, now.record.time_us, tune::VOLUME_AFTER_US, tune::VOLUME_EVERY_US)
        {
            chord(&[], key, out);
        }
        self.slide_volume(now, out);

        let sideways = push_along(now.record.left_stick.x, now.record.left_stick.y);
        if let Some(forward) =
            self.switch.step(sideways, now.record.time_us, tune::SWITCH_AFTER_US, tune::SWITCH_EVERY_US)
        {
            if !self.switching {
                self.switching = true;
                out.push(Action::Down(PcKey::Alt));
            }
            chord(if forward { &[] } else { &[PcKey::Shift] }, PcKey::Tab, out);
        }

        if now.press == Some(true) && !now.pressed.has(Button::Bottom) {
            chord(&[PcKey::Ctrl], PcKey::Tab, out);
        }
        if now.left_pressed {
            chord(&[PcKey::Ctrl, PcKey::Shift], PcKey::Tab, out);
        }
        for (button, held, key) in [
            (Button::Bottom, &[][..], PcKey::PlayPause),
            (Button::Left, &[], PcKey::Mute),
            (Button::R1, &[], PcKey::Enter),
            (Button::Top, &[PcKey::Windows], PcKey::Tab),
            (Button::Right, &[PcKey::Ctrl], PcKey::W),
            (Button::Up, &[PcKey::Windows], PcKey::Up),
            (Button::Down, &[PcKey::Windows], PcKey::Down),
            (Button::DpadLeft, &[PcKey::Windows], PcKey::Left),
            (Button::DpadRight, &[PcKey::Windows], PcKey::Right),
        ] {
            if now.pressed.has(button) {
                chord(held, key, out);
            }
        }
    }

    /// Sliding along the touchpad turns the volume.
    fn slide_volume(&mut self, now: &Moment<'_>, out: &mut Vec<Action>) {
        let on_pad =
            |finger: usize| now.record.touches.get(finger).copied().flatten().map(|t| (finger, t.at.x));
        // The finger that began goes on; only then the other one's turn comes.
        let sliding =
            self.slid.and_then(|(finger, _)| on_pad(finger)).or_else(|| on_pad(0)).or_else(|| on_pad(1));
        let Some((finger, at)) = sliding.filter(|(_, x)| x.is_finite()) else {
            self.slid = None;
            return;
        };
        if self.slid.is_none_or(|(before, _)| before != finger) {
            self.slid = Some((finger, at));
        }
        let Some((_, from)) = self.slid else { return };
        let steps = ((at - from) / VOLUME_SLIDE).trunc();
        if steps != 0.0 {
            self.slid = Some((finger, from + steps * VOLUME_SLIDE));
            let key = if steps > 0.0 { PcKey::VolumeUp } else { PcKey::VolumeDown };
            (0..steps.abs() as u32).for_each(|_| chord(&[], key, out));
        }
    }
}

/// Is a stick pushed along one axis, and which way? `None` for a small push
/// or one that is mostly along the other axis.
fn push_along(wanted: f32, other: f32) -> Option<bool> {
    (wanted.abs() >= tune::PUSH && wanted.abs() > other.abs()).then_some(wanted > 0.0)
}
