//! Moving around the PC, and the quick actions while L1 is held.

use crate::layout::Way;
use crate::lock_on::{LockOn, Steer, bend};
use crate::repeat::Repeat;
use crate::shortcut::Shortcut;
use crate::{Desk, Does, Habits, Layout, Preferences, Row, WHEEL};
use model::tuning::{moving as tune, typing};
use model::{Action, Area, Button, ButtonSet, Feel, MenuStep, PadRecord, PcKey, Target, Touch, Vec2};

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
    /// The right trigger alone went down or up.
    pub(crate) pull: Option<bool>,
    /// The left trigger went down.
    pub(crate) left_pressed: bool,
    pub(crate) left_down: bool,
    pub(crate) calm: bool,
    pub(crate) has_gyro: bool,
    /// What the person most likely goes to next, if that is clear.
    pub(crate) next: Option<Target>,
}

/// Presses a key while others are held.
pub(crate) fn chord(held: &[PcKey], key: PcKey, out: &mut Vec<Action>) {
    out.extend(held.iter().map(|k| Action::Down(*k)));
    out.extend([Action::Down(key), Action::Up(key)]);
    out.extend(held.iter().rev().map(|k| Action::Up(*k)));
}

/// Does what one of the person's own shortcuts stands for.
pub(crate) fn shortcut(which: u8, all: &[Shortcut; 8], out: &mut Vec<Action>) {
    match all.get(usize::from(which)) {
        Some(Shortcut::Keys(chord)) => chord.press(out),
        Some(Shortcut::Open) => out.push(Action::Open(which)),
        Some(Shortcut::Unset) | None => {}
    }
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
    /// The button for escape or back, and when it went down, until it has
    /// done its work.
    esc: Option<(Button, u64)>,
    erase: Repeat<()>,
    fingers: [Option<Touch>; 2],
    pair: Option<Pair>,
    clicks: Clicks,
    coast: Coast,
    shake: Shake,
    hop: Repeat<Button>,
    /// Buttons with a second job that are down.
    waiting: [Option<Waiting>; Layout::BUTTONS.len()],
    /// Since when drag lock holds the left button.
    drag: Option<u64>,
}

/// A button with two jobs, while it is not yet clear which one is meant.
#[derive(Clone, Copy, Debug)]
struct Waiting {
    since_us: u64,
    /// What a short press does, and a hold.
    press: Does,
    hold: Does,
    /// The hold was done, so letting go does nothing.
    held: bool,
}

/// Two fingers on the touchpad.
#[derive(Clone, Copy, Debug)]
struct Pair {
    since_us: u64,
    from: [Vec2; 2],
    now: [Vec2; 2],
    means: Gesture,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Gesture {
    /// Not far enough to tell.
    Unknown,
    /// Sideways and fast: back or forward, once it is over.
    Sideways,
    Scroll,
    /// Apart or together. The distance that was counted last.
    Zoom(f32),
}

impl Pair {
    fn apart(at: [Vec2; 2]) -> f32 {
        // The pad is about twice as wide as it is high.
        Vec2::new(at[0].x - at[1].x, (at[0].y - at[1].y) * 0.5).length()
    }

    /// How far both have moved together.
    fn moved(&self) -> Vec2 {
        let by = (self.now[0] - self.from[0] + self.now[1] - self.from[1]) * 0.5;
        Vec2::new(by.x, by.y * 0.5)
    }

    fn tell(&mut self, time_us: u64) {
        let moved = self.moved();
        let spread = (Self::apart(self.now) - Self::apart(self.from)).abs();
        let quick = time_us.saturating_sub(self.since_us) < tune::SWIPE_WITHIN_US;
        self.means = match self.means {
            Gesture::Unknown if spread > tune::GESTURE_KNOWN && spread > moved.length() => {
                Gesture::Zoom(Self::apart(self.from))
            }
            Gesture::Unknown if moved.length() <= tune::GESTURE_KNOWN => Gesture::Unknown,
            Gesture::Unknown | Gesture::Sideways if quick && moved.x.abs() > 2.0 * moved.y.abs() => {
                Gesture::Sideways
            }
            Gesture::Unknown | Gesture::Sideways => Gesture::Scroll,
            known @ (Gesture::Scroll | Gesture::Zoom(_)) => known,
        };
    }
}

/// Something that the pointer and keys alone can't do.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Asked {
    Speak,
    Command,
    Read,
    Keyboard,
    /// With the speed of the flick that asked for it.
    Row(Row, Option<f32>),
    /// Speaking is over.
    Done,
    Laser,
    Carry,
    Menu,
    /// Where is the pointer?
    Find,
}

/// Which mouse buttons are down, and what holds each of them. Two things can
/// hold the same one, such as the trigger and the touchpad.
#[derive(Clone, Copy, Debug, Default)]
struct Clicks([Option<PcKey>; Layout::BUTTONS.len() + 3]);

/// Places in [`Clicks`] after those of the buttons.
const TRIGGER: usize = Layout::BUTTONS.len();
const TOUCHPAD: usize = TRIGGER + 1;
const DRAG: usize = TOUCHPAD + 1;

impl Clicks {
    fn set(&mut self, holder: usize, key: Option<PcKey>, out: &mut Vec<Action>) {
        let Some(place) = self.0.get_mut(holder) else { return };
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

    fn holds(&self, key: PcKey) -> bool {
        self.0.contains(&Some(key))
    }

    fn count(&self, key: PcKey) -> usize {
        self.0.iter().filter(|k| **k == Some(key)).count()
    }

    fn any(&self) -> bool {
        self.0.iter().any(Option::is_some)
    }
}

impl Moving {
    /// `may_act` is false for Share and Options when they were held together.
    /// `writing` gives some buttons the work that goes with speaking.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn step(
        &mut self,
        now: &Moment<'_>,
        desk: &Desk<'_>,
        wishes: &Preferences,
        habits: &mut Habits,
        may_act: bool,
        writing: bool,
        out: &mut Vec<Action>,
    ) -> Option<Asked> {
        let slow = self.is_slow(now.record.buttons, &wishes.layout);
        let swipe = self.point(now, desk, wishes, habits, slow, out);
        self.touch(now, desk, wishes.gestures, slow, out);
        self.click(TRIGGER, now.pull, PcKey::MouseLeft, now, desk, habits, out);

        let speed = bend(now.record.left_stick, tune::STICK_DEAD, tune::SCROLL_CURVE)
            * (tune::SCROLL_SPEED * wishes.scroll_speed);
        let speed = if wishes.glide { self.coast.step(speed, now) } else { speed };
        if speed * now.dt != Vec2::ZERO {
            out.push(Action::Scroll(speed * now.dt));
        }
        if !(wishes.hop && !writing && self.hop_on(now, desk)) {
            self.arrows.step(now.record, out);
        }

        let mut asked = swipe;
        if wishes.find && self.shake.step(now.record.right_stick, now.record.time_us) {
            asked = Some(Asked::Find);
        }
        let mut erasing = false;
        for (place, (button, does)) in wishes.layout.each().enumerate() {
            let overridden = writing
                && !matches!(does, Does::Speak | Does::SayCommand)
                && matches!(button, Button::Left | Button::Right | Button::R1);
            let second = if overridden { Does::Nothing } else { wishes.layout.held(button) };
            let (does, special) = match (writing, button, does) {
                (_, _, Does::Speak | Does::SayCommand) | (false, _, _) => (does, None),
                (true, Button::Left, _) => (Does::Erase, None),
                (true, Button::Right, _) => (Does::Nothing, Some(Asked::Done)),
                (true, Button::R1, _) => (Does::Enter, None),
                (true, _, _) => (does, None),
            };
            // These two can still become the pair that switches the app off,
            // so they count when they are let go.
            let late = matches!(button, Button::Share | Button::Options);
            if second != Does::Nothing && now.pressed.has(button) {
                let since_us = now.record.time_us;
                if let Some(slot) = self.waiting.get_mut(place) {
                    *slot = Some(Waiting { since_us, press: does, hold: second, held: false });
                }
            }
            if let Some(two) = self.waiting.get(place).copied().flatten() {
                erasing |= two.held && two.hold == Does::Erase && now.record.buttons.has(button);
                let long = now.record.time_us.saturating_sub(two.since_us) >= tune::HOLD_FOR_SECOND_US;
                // Share and Options together switch the app off, not this.
                let pair = late
                    && (!may_act
                        || (now.record.buttons.has(Button::Share)
                            && now.record.buttons.has(Button::Options)));
                if now.let_go.has(button) {
                    if let Some(slot) = self.waiting.get_mut(place) {
                        *slot = None;
                    }
                    self.clicks.set(place, None, out);
                    if !two.held && !(late && !may_act) {
                        asked = self.tap(two.press, button, now, desk, habits, wishes, out).or(asked);
                    }
                } else if long && !two.held && !pair {
                    if let Some(slot) = self.waiting.get_mut(place) {
                        *slot = Some(Waiting { held: true, ..two });
                    }
                    match two.hold.way() {
                        // Down until the button is let go.
                        Way::Hold(key) => self.click(place, Some(true), key, now, desk, habits, out),
                        Way::Press(..) | Way::Shortcut(_) | Way::Special => {
                            asked = self.tap(two.hold, button, now, desk, habits, wishes, out).or(asked);
                        }
                    }
                    out.push(Action::Feel(Feel::Tick));
                }
                continue;
            }
            let started = if late { may_act && now.let_go.has(button) } else { now.pressed.has(button) };
            if started && special.is_some() {
                asked = special;
            }
            if now.let_go.has(button) {
                // Whatever it began. It may do something else by now, because
                // another program came to the front.
                self.clicks.set(place, None, out);
            }
            match does.way() {
                Way::Hold(key) if late => {
                    // Something else may be holding it for a drag.
                    if started && !self.clicks.holds(key) {
                        out.extend(self.lock.finish().map(Action::MoveTo));
                        chord(&[], key, out);
                    }
                }
                Way::Hold(key) => self.click(place, changed(now, button), key, now, desk, habits, out),
                Way::Press(held, key) if started => chord(held, key, out),
                Way::Press(..) => {}
                Way::Shortcut(which) if started => shortcut(which, &wishes.shortcuts, out),
                Way::Shortcut(_) => {}
                Way::Special if does == Does::Erase => erasing |= now.record.buttons.has(button),
                Way::Special if started => asked = self.special(does, button, late, now, desk, out).or(asked),
                Way::Special => {}
            }
        }
        let erase = self.erase.step(
            erasing.then_some(()),
            now.record.time_us,
            tune::REPEAT_AFTER_US,
            tune::REPEAT_EVERY_US,
        );
        if erase.is_some() {
            chord(&[], PcKey::Backspace, out);
        }
        self.escape_or_back(now, out);
        // A click while dragging drops what is carried, and a lock that was
        // forgotten lets go by itself.
        let clicked = now.press == Some(true) && self.clicks.count(PcKey::MouseLeft) > 1;
        let forgotten =
            self.drag.is_some_and(|at| now.record.time_us.saturating_sub(at) >= tune::DRAG_LOCK_US);
        if clicked || forgotten {
            self.drop_drag(out);
        }
        asked
    }

    /// One press holds the left button down, the next lets it go.
    pub(crate) fn drag_lock(&mut self, time_us: u64, out: &mut Vec<Action>) {
        if self.drag.is_some() {
            self.drop_drag(out);
        } else {
            self.drag = Some(time_us);
            out.extend(self.lock.finish().map(Action::MoveTo));
            self.clicks.set(DRAG, Some(PcKey::MouseLeft), out);
        }
    }

    pub(crate) const fn dragging(&self) -> bool {
        self.drag.is_some()
    }

    fn drop_drag(&mut self, out: &mut Vec<Action>) {
        self.drag = None;
        self.clicks.set(DRAG, None, out);
    }

    /// Is a button down that makes the pointer slow, as its job or as the
    /// second one that it has begun?
    fn is_slow(&self, down: ButtonSet, layout: &Layout) -> bool {
        layout.each().zip(&self.waiting).any(|((button, does), waiting)| {
            let now = match waiting {
                Some(two) if two.held => two.hold,
                Some(_) => Does::Nothing,
                None => does,
            };
            now == Does::SlowPointer && down.has(button)
        })
    }

    /// Does a job once, as for a short press of a button that has two.
    #[allow(clippy::too_many_arguments)]
    fn tap(
        &mut self,
        does: Does,
        button: Button,
        now: &Moment<'_>,
        desk: &Desk<'_>,
        habits: &mut Habits,
        wishes: &Preferences,
        out: &mut Vec<Action>,
    ) -> Option<Asked> {
        match does.way() {
            Way::Shortcut(which) => shortcut(which, &wishes.shortcuts, out),
            // Something else may be holding it for a drag.
            Way::Hold(key) if !self.clicks.holds(key) => {
                let to = self.lock.finish();
                out.extend(to.map(Action::MoveTo));
                self.lock.clicked(to.unwrap_or(desk.pointer), now.record.time_us, desk, habits);
                chord(&[], key, out);
            }
            Way::Hold(_) => {}
            Way::Press(held, key) => chord(held, key, out),
            Way::Special if does == Does::Erase => chord(&[], PcKey::Backspace, out),
            // `late`, so escape counts at once and does not wait to be back.
            Way::Special => return self.special(does, button, true, now, desk, out),
        }
        None
    }

    /// The arrows go to the next thing on that side. False when there is none,
    /// or in a text, where they move the cursor as always.
    fn hop_on(&mut self, now: &Moment<'_>, desk: &Desk<'_>) -> bool {
        let sides = [
            (Button::Up, Vec2::new(0.0, -1.0)),
            (Button::Down, Vec2::new(0.0, 1.0)),
            (Button::DpadLeft, Vec2::new(-1.0, 0.0)),
            (Button::DpadRight, Vec2::new(1.0, 0.0)),
        ];
        let held = sides.into_iter().find(|(button, _)| now.record.buttons.has(*button));
        if held.is_none_or(|(_, side)| !self.lock.can_hop(side, desk)) {
            self.hop = Repeat::default();
            // An arrow that is still down from a hop is not a key all at once.
            return held.is_some() && self.lock.has_hopped(now.record.time_us);
        }
        let due =
            self.hop.step(held.map(|h| h.0), now.record.time_us, tune::HOP_AFTER_US, tune::HOP_EVERY_US);
        if let (Some(_), Some((_, side))) = (due, held) {
            self.lock.hop(side, now.record.time_us, desk);
        }
        true
    }

    /// The work of a button that is more than one key.
    fn special(
        &mut self,
        does: Does,
        button: Button,
        late: bool,
        now: &Moment<'_>,
        desk: &Desk<'_>,
        out: &mut Vec<Action>,
    ) -> Option<Asked> {
        if does == Does::Escape {
            if late {
                chord(&[], PcKey::Escape, out);
            } else {
                self.esc = Some((button, now.record.time_us));
            }
        } else if does == Does::Middle {
            // While something is dragged, nothing may jump to a guess.
            if let Some(next) = now.next.filter(|_| !self.clicks.any() && !now.left_down) {
                self.lock.go_to(next, now.record.time_us, desk);
            } else {
                self.lock.stop();
                out.push(Action::MoveTo(desk.screen.middle()));
            }
        } else if does == Does::NextScreen {
            self.lock.stop();
            out.push(Action::NextScreen);
        } else if does == Does::DragLock {
            self.drag_lock(now.record.time_us, out);
        } else if does == Does::CloseWindow {
            out.push(Action::CloseWindow);
        }
        [
            (Does::Speak, Asked::Speak),
            (Does::SayCommand, Asked::Command),
            (Does::ReadAloud, Asked::Read),
            (Does::Keyboard, Asked::Keyboard),
            (Does::Windows, Asked::Row(Row::Windows, None)),
            (Does::Taskbar, Asked::Row(Row::Taskbar, None)),
            (Does::Laser, Asked::Laser),
            (Does::Carry, Asked::Carry),
            (Does::QuickMenu, Asked::Menu),
        ]
        .into_iter()
        .find_map(|(what, asked)| (what == does).then_some(asked))
    }

    /// The thing the pointer holds on to.
    pub(crate) fn aim(&self, time_us: u64) -> Option<Area> {
        self.lock.aim(time_us)
    }

    /// A mouse button goes down or up.
    #[allow(clippy::too_many_arguments)]
    fn click(
        &mut self,
        holder: usize,
        change: Option<bool>,
        key: PcKey,
        now: &Moment<'_>,
        desk: &Desk<'_>,
        habits: &mut Habits,
        out: &mut Vec<Action>,
    ) {
        let Some(down) = change else { return };
        if down {
            // A click during a glide means the thing it is gliding to.
            let to = self.lock.finish();
            out.extend(to.map(Action::MoveTo));
            self.lock.clicked(to.unwrap_or(desk.pointer), now.record.time_us, desk, habits);
        }
        self.clicks.set(holder, down.then_some(key), out);
    }

    fn point(
        &mut self,
        now: &Moment<'_>,
        desk: &Desk<'_>,
        wishes: &Preferences,
        habits: &mut Habits,
        slow: bool,
        out: &mut Vec<Action>,
    ) -> Option<Asked> {
        let precise = if slow { tune::SLOWED } else { 1.0 };
        if now.has_gyro && now.left_down {
            let calm = if now.calm { typing::STEADY_SHARE * precise } else { precise };
            let by = now.tilted * (desk.screen.size().x / tune::TILT_ACROSS * calm);
            if by.is_finite() && by != Vec2::ZERO {
                self.lock.stop();
                out.push(Action::MoveBy(by));
            }
        }
        let slowed = if slow || (now.left_down && !now.has_gyro) { tune::SLOWED } else { 1.0 };
        let share = wishes.pointer_speed * slowed;
        // While something is dragged, or aimed at exactly, nothing may jump.
        let jumps = wishes.lock_on && !self.clicks.any() && !now.left_down && !slow;
        let stick = now.record.right_stick;
        match self.lock.step(stick, now.record.time_us, now.dt, desk, wishes, habits, share, jumps) {
            Some(Steer::Swipe(up, speed)) => {
                return Some(Asked::Row(if up { Row::Windows } else { Row::Taskbar }, Some(speed)));
            }
            Some(Steer::To(at)) => out.push(Action::MoveTo(at)),
            Some(Steer::Landed(at)) => out.extend([Action::MoveTo(at), Action::Feel(Feel::Tick)]),
            Some(Steer::By(by)) => out.push(Action::MoveBy(by)),
            None => {}
        }
        None
    }

    /// The touchpad as on a laptop: one finger moves, two scroll.
    fn touch(
        &mut self,
        now: &Moment<'_>,
        desk: &Desk<'_>,
        gestures: bool,
        slow: bool,
        out: &mut Vec<Action>,
    ) {
        let before = std::mem::replace(&mut self.fingers, now.record.touches);
        match (before, self.fingers) {
            ([Some(was), None], [Some(is), None]) | ([None, Some(was)], [None, Some(is)]) => {
                let precise = if slow { tune::SLOWED } else { 1.0 };
                let by = (is.at - was.at) * (tune::TOUCH_ACROSS * desk.screen.size().x * precise);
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
                if gestures {
                    self.two_fingers([c.at, d.at], by, now.record.time_us, out);
                } else if by != Vec2::ZERO {
                    out.push(Action::Scroll(by));
                }
            }
            _ => {}
        }
        if self.fingers.iter().any(Option::is_none)
            && let Some(pair) = self.pair.take()
            && pair.means == Gesture::Sideways
            && pair.moved().x.abs() >= tune::SWIPE_ACROSS
        {
            // As on a laptop: pushing the page to the right goes back.
            chord(&[], if pair.moved().x > 0.0 { PcKey::Back } else { PcKey::Forward }, out);
        }
        if let Some(down) = changed(now, Button::Touchpad) {
            let both = self.fingers.iter().all(Option::is_some);
            let key = if both { PcKey::MouseRight } else { PcKey::MouseLeft };
            self.clicks.set(TOUCHPAD, down.then_some(key), out);
        }
    }

    fn two_fingers(&mut self, at: [Vec2; 2], scroll: Vec2, time_us: u64, out: &mut Vec<Action>) {
        let pair =
            self.pair.get_or_insert(Pair { since_us: time_us, from: at, now: at, means: Gesture::Unknown });
        pair.now = at;
        pair.tell(time_us);
        match &mut pair.means {
            Gesture::Unknown | Gesture::Sideways => {}
            Gesture::Scroll => {
                if scroll != Vec2::ZERO {
                    out.push(Action::Scroll(scroll));
                }
            }
            Gesture::Zoom(counted) => {
                let steps = ((Pair::apart(at) - *counted) / tune::ZOOM_STEP).trunc();
                if steps != 0.0 && steps.is_finite() {
                    *counted += steps * tune::ZOOM_STEP;
                    // Turning the wheel up with Ctrl makes things larger.
                    out.push(Action::Down(PcKey::Ctrl));
                    out.push(Action::Scroll(Vec2::new(0.0, -steps)));
                    out.push(Action::Up(PcKey::Ctrl));
                }
            }
        }
    }

    fn escape_or_back(&mut self, now: &Moment<'_>, out: &mut Vec<Action>) {
        let Some((button, since_us)) = self.esc else { return };
        if now.record.time_us.saturating_sub(since_us) >= tune::HOLD_FOR_BACK_US {
            self.esc = None;
            chord(&[], PcKey::Back, out);
        } else if now.let_go.has(button) {
            self.esc = None;
            chord(&[], PcKey::Escape, out);
        }
    }
}

/// A page that goes on after the stick was let go, and gets slower, as on a
/// phone.
#[derive(Clone, Copy, Debug, Default)]
struct Coast {
    /// Notches a second.
    speed: Vec2,
    /// The fastest a moment ago, and when.
    fast: Option<(Vec2, u64)>,
}

impl Coast {
    fn step(&mut self, pushed: Vec2, now: &Moment<'_>) -> Vec2 {
        let time_us = now.record.time_us;
        if pushed != Vec2::ZERO {
            // Letting go takes a few readings, so the slower ones among them
            // do not count.
            let is_old = |at: u64| time_us.saturating_sub(at) > tune::COAST_REMEMBERS_US;
            if self.fast.is_none_or(|(fast, at)| pushed.length() >= fast.length() || is_old(at)) {
                self.fast = Some((pushed, time_us));
            }
            self.speed = Vec2::ZERO;
            return pushed;
        }
        if let Some((fast, at)) = self.fast.take()
            && time_us.saturating_sub(at) <= tune::COAST_REMEMBERS_US
            && fast.length() >= tune::COAST_FROM
        {
            self.speed = fast * tune::COAST_SHARE;
        }
        // Any press means: stop here.
        if now.pressed != ButtonSet::EMPTY || now.press == Some(true) || now.left_pressed {
            self.speed = Vec2::ZERO;
        }
        self.speed = self.speed * (-now.dt / tune::COAST_SLOWS).exp();
        if self.speed.length() < tune::COAST_ENDS {
            self.speed = Vec2::ZERO;
        }
        self.speed
    }
}

/// The right stick goes quickly from side to side, as a hand shakes a mouse
/// to find the pointer.
#[derive(Clone, Copy, Debug, Default)]
struct Shake {
    /// The side it was on last.
    right: bool,
    turns: u32,
    since_us: u64,
}

impl Shake {
    fn step(&mut self, stick: Vec2, time_us: u64) -> bool {
        if stick.x.abs() < tune::SHAKE_FAR || stick.x.abs() < 2.0 * stick.y.abs() {
            return false;
        }
        let right = stick.x > 0.0;
        if self.turns == 0 || time_us.saturating_sub(self.since_us) > tune::SHAKE_WITHIN_US {
            *self = Self { right, turns: 1, since_us: time_us };
            return false;
        }
        if right == self.right {
            return false;
        }
        (self.right, self.turns) = (right, self.turns + 1);
        if self.turns < tune::SHAKE_TURNS {
            return false;
        }
        self.turns = 0;
        true
    }
}

/// The sticks move and size the window in front.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Carrying {
    /// Parts of pixels that were left over.
    rest: [Vec2; 2],
}

/// How moving a window goes on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Carried {
    Waits,
    Moved,
    Done,
}

impl Carrying {
    pub(crate) fn step(&mut self, now: &Moment<'_>, screen: Area, out: &mut Vec<Action>) -> Carried {
        for (button, key) in [
            (Button::Up, PcKey::Up),
            (Button::Down, PcKey::Down),
            (Button::DpadLeft, PcKey::Left),
            (Button::DpadRight, PcKey::Right),
        ] {
            if now.pressed.has(button) {
                chord(&[PcKey::Windows], key, out);
                return Carried::Moved;
            }
        }
        let done = [Button::Right, Button::Left, Button::Top, Button::R1, Button::L1];
        if now.press == Some(true) || now.left_pressed || done.into_iter().any(|b| now.pressed.has(b)) {
            return Carried::Done;
        }
        let speed = tune::CARRY_SPEED * screen.size().x * now.dt;
        let mut whole = [now.record.right_stick, now.record.left_stick];
        for (stick, rest) in whole.iter_mut().zip(&mut self.rest) {
            let by = bend(*stick, tune::STICK_DEAD, tune::STICK_CURVE) * speed + *rest;
            *stick = Vec2::new(by.x.trunc(), by.y.trunc());
            *rest = by - *stick;
        }
        let [by, grow] = whole;
        if by == Vec2::ZERO && grow == Vec2::ZERO {
            return Carried::Waits;
        }
        out.push(Action::Window { by, grow });
        Carried::Moved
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
    wheel: Wheel,
    /// Which finger slides, and where it counted last.
    slid: Option<(usize, f32)>,
}

/// Share of the touchpad's width that is one volume step.
const VOLUME_SLIDE: f32 = 0.06;

/// The wheel under the right stick. Letting go of L1 does what is chosen.
#[derive(Clone, Copy, Debug, Default)]
struct Wheel {
    /// The slice, and when the stick was last on it.
    chosen: Option<(usize, u64)>,
}

impl Wheel {
    fn step(&mut self, now: &Moment<'_>, out: &mut Vec<Action>) {
        let (stick, time_us) = (now.record.right_stick, now.record.time_us);
        let tilt = stick.length();
        if tilt >= tune::PUSH {
            let slice = slice_at(stick);
            if self.chosen.map(|(before, _)| before) != Some(slice) {
                out.push(Action::Feel(Feel::Tick));
            }
            self.chosen = Some((slice, time_us));
        } else if tilt >= tune::PUSH / 2.0 {
            // On its way back. The choice stays.
            self.chosen = self.chosen.map(|(slice, _)| (slice, time_us));
        } else {
            // The thumb often lets go a moment before the finger does.
            self.chosen = self.chosen.filter(|(_, at)| time_us.saturating_sub(*at) < tune::WHEEL_KEEPS_US);
        }
    }
}

/// Which slice a direction is in, clockwise from the top.
fn slice_at(stick: Vec2) -> usize {
    let slices = WHEEL.len() as f32;
    let turn = stick.x.atan2(-stick.y) / std::f32::consts::TAU;
    (turn * slices).round().rem_euclid(slices) as usize % WHEEL.len()
}

impl Quick {
    /// The slice of the wheel that is chosen now.
    pub(crate) fn slice(&self) -> Option<usize> {
        // While windows are being switched, letting go picks the window.
        self.wheel.chosen.map(|(slice, _)| slice).filter(|_| !self.switching)
    }

    pub(crate) fn step(&mut self, now: &Moment<'_>, out: &mut Vec<Action>) {
        self.wheel.step(now, out);
        let up_or_down = [(Button::Up, PcKey::VolumeUp), (Button::Down, PcKey::VolumeDown)]
            .into_iter()
            .find_map(|(button, key)| now.record.buttons.has(button).then_some(key));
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

        if now.pull == Some(true) {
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

/// Going through the quick menu with the left stick, the arrows and the
/// shoulder buttons.
#[derive(Clone, Debug, Default)]
pub(crate) struct Browsing(Repeat<MenuStep>);

/// How it goes on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Browsed {
    Waits,
    Moved,
    Chose,
}

impl Browsing {
    pub(crate) fn step(&mut self, now: &Moment<'_>, out: &mut Vec<Action>) -> Browsed {
        if now.press == Some(true) {
            out.push(Action::Menu(MenuStep::Choose));
            return Browsed::Chose;
        }
        for (button, step) in [(Button::L1, MenuStep::GroupBefore), (Button::R1, MenuStep::GroupAfter)] {
            if now.pressed.has(button) {
                out.push(Action::Menu(step));
                return Browsed::Moved;
            }
        }
        let stick = now.record.left_stick;
        let arrow = [
            (Button::Up, MenuStep::Up),
            (Button::Down, MenuStep::Down),
            (Button::DpadLeft, MenuStep::Left),
            (Button::DpadRight, MenuStep::Right),
        ]
        .into_iter()
        .find_map(|(button, step)| now.record.buttons.has(button).then_some(step));
        let pushed = push_along(stick.y, stick.x)
            .map(|down| if down { MenuStep::Down } else { MenuStep::Up })
            .or_else(|| {
                push_along(stick.x, stick.y).map(|right| if right { MenuStep::Right } else { MenuStep::Left })
            });
        let held = arrow.or(pushed);
        match self.0.step(held, now.record.time_us, tune::SWITCH_AFTER_US, tune::PICK_EVERY_US) {
            Some(step) => {
                out.push(Action::Menu(step));
                Browsed::Moved
            }
            None => Browsed::Waits,
        }
    }
}

/// Moving along a row of windows or apps with the keyboard's arrows, from
/// either stick or the D-pad.
#[derive(Clone, Debug, Default)]
pub(crate) struct Picking {
    arrows: Arrows,
    sticks: Repeat<PcKey>,
}

/// How picking goes on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Pick {
    /// Nothing happened.
    Waits,
    /// The person moved along.
    Moved,
    /// Something was picked.
    Picked,
    /// Left without picking.
    Left,
}

impl Picking {
    pub(crate) fn step(&mut self, now: &Moment<'_>, out: &mut Vec<Action>) -> Pick {
        let before = out.len();
        self.arrows.step(now.record, out);
        let stick = [now.record.right_stick, now.record.left_stick]
            .into_iter()
            .max_by(|a, b| a.length().total_cmp(&b.length()))
            .unwrap_or_default();
        let along = push_along(stick.x, stick.y).map(|right| if right { PcKey::Right } else { PcKey::Left });
        let across = push_along(stick.y, stick.x).map(|down| if down { PcKey::Down } else { PcKey::Up });
        if let Some(key) =
            self.sticks.step(along.or(across), now.record.time_us, tune::SWITCH_AFTER_US, tune::PICK_EVERY_US)
        {
            chord(&[], key, out);
        }
        if out.len() > before {
            return Pick::Moved;
        }
        if now.press == Some(true) || now.pressed.has(Button::R1) {
            chord(&[], PcKey::Enter, out);
            return Pick::Picked;
        }
        let others = [Button::Right, Button::Left, Button::Top, Button::LeftStick, Button::RightStick];
        if now.left_pressed || others.into_iter().any(|b| now.pressed.has(b)) {
            chord(&[], PcKey::Escape, out);
            return Pick::Left;
        }
        Pick::Waits
    }
}

/// Is a stick pushed along one axis, and which way? `None` for a small push
/// or one that is mostly along the other axis.
fn push_along(wanted: f32, other: f32) -> Option<bool> {
    (wanted.abs() >= tune::PUSH && wanted.abs() > other.abs()).then_some(wanted > 0.0)
}
