//! The modes, and what moves between them.

use crate::moving::{Arrows, Moment, Moving, Quick, chord};
use crate::trigger::{Edge, Trigger};
use crate::typist::{Method, Output, Typist, View};
use model::tuning::moving as tune;
use model::{Action, Area, Button, ButtonSet, Feel, PadAbilities, PadRecord, PcKey, Target, Vec2};
use words::{Guess, Request};

/// What the PC looks like at the moment of a reading.
#[derive(Clone, Copy, Debug)]
pub struct Desk<'a> {
    /// Where the pointer is, in pixels of the whole desktop.
    pub pointer: Vec2,
    /// The screen it is on.
    pub screen: Area,
    /// Things worth pointing at. May be empty.
    pub targets: &'a [Target],
}

/// Which mode the app is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Sends nothing at all.
    Off(OffReason),
    /// Pointer, clicks and scrolling.
    Moving,
    /// The keyboard is open.
    Typing,
    /// Quick actions, while L1 is held.
    Quick,
}

/// Why nothing is sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OffReason {
    /// The person switched it off.
    Person,
    /// The controller went away.
    PadLost,
    /// A game is in front.
    Game,
    /// The PC is locked or asleep.
    Locked,
}

/// News that does not come from the controller.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum News {
    /// The controller is back, or there is a new one.
    PadBack(PadAbilities),
    /// The controller went away.
    PadLost,
    /// Another window is in front now.
    OtherWindow,
    /// A game came to the front, or left it.
    Game(bool),
    /// The PC was locked or sent to sleep, or came back.
    Locked(bool),
    /// The person asked for off, or for on again, from outside the controller.
    OffOrOn,
}

/// What the person can set.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Preferences {
    /// Place in the list of aim speeds, from 0.
    pub aim_speed: usize,
    /// The stick jumps to buttons instead of only moving the pointer.
    pub lock_on: bool,
    /// Times the usual speed of the pointer with the stick.
    pub pointer_speed: f32,
    /// Times the usual speed of scrolling.
    pub scroll_speed: f32,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            aim_speed: model::tuning::typing::DEFAULT_AIM_SPEED,
            lock_on: true,
            pointer_speed: 1.0,
            scroll_speed: 1.0,
        }
    }
}

/// What one reading led to.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Decision {
    /// Things to do, in order.
    pub actions: Vec<Action>,
    /// A question for the word guesser.
    pub ask: Option<Request>,
}

/// Decides what every press, tilt and swipe means on the whole PC.
#[derive(Clone, Debug)]
pub struct Brain {
    preferences: Preferences,
    pad: PadAbilities,
    /// Reasons to be off: person, pad lost, game, locked.
    off: [bool; 4],
    mode: Mode,
    moving: Moving,
    quick: Quick,
    typing: Typing,
    before: Option<Before>,
    rested: Rested,
    both_since_us: Option<u64>,
    ticked_us: u64,
}

#[derive(Clone, Copy, Debug)]
struct Before {
    time_us: u64,
    buttons: ButtonSet,
    left: Trigger,
    right: Trigger,
    /// Share or Options was held together with the other, so letting go does
    /// nothing. Also true for buttons that were down when this mode began.
    spoiled: bool,
}

/// What has been let go since this mode began. A stick that was turning the
/// volume must not send the pointer flying when L1 is let go first.
#[derive(Clone, Copy, Debug, Default)]
struct Rested {
    left: bool,
    right: bool,
    arrows: bool,
}

const ARROWS: [Button; 4] = [Button::Up, Button::Down, Button::DpadLeft, Button::DpadRight];

impl Rested {
    /// The reading without what is still held from before.
    fn hide_held(&mut self, record: &PadRecord) -> PadRecord {
        // A broken value is not less than anything, so it counts as pushed.
        let rests = |stick: Vec2| stick.length() < tune::STICK_RESTS;
        self.left |= rests(record.left_stick);
        self.right |= rests(record.right_stick);
        self.arrows |= !ARROWS.into_iter().any(|b| record.buttons.has(b));
        let mut seen = *record;
        if !self.left {
            seen.left_stick = Vec2::ZERO;
        }
        if !self.right {
            seen.right_stick = Vec2::ZERO;
        }
        if !self.arrows {
            ARROWS.into_iter().for_each(|b| seen.buttons.set(b, false));
        }
        seen
    }
}

/// The open keyboard, and how the person is aiming at it.
#[derive(Clone, Debug)]
struct Typing {
    typist: Typist,
    arrows: Arrows,
    /// Degrees tilted since a stick or finger was last used.
    tilted: f32,
}

impl Brain {
    /// Starts off, waiting for a controller.
    #[must_use]
    pub fn new(preferences: Preferences) -> Self {
        Self {
            preferences,
            pad: PadAbilities::default(),
            off: [false, true, false, false],
            mode: Mode::Off(OffReason::PadLost),
            moving: Moving::default(),
            quick: Quick::default(),
            typing: Typing {
                typist: Typist::new(Method::TwoSticks, preferences.aim_speed),
                arrows: Arrows::default(),
                tilted: 0.0,
            },
            before: None,
            rested: Rested::default(),
            both_since_us: None,
            ticked_us: 0,
        }
    }

    /// Uses other settings from now on.
    pub fn set_preferences(&mut self, preferences: Preferences) {
        self.preferences = preferences;
        self.typing.typist.set_aim_speed(preferences.aim_speed);
    }

    /// The current mode.
    #[must_use]
    pub const fn mode(&self) -> Mode {
        self.mode
    }

    /// What the keyboard looks like, while it is open.
    #[must_use]
    pub fn keyboard(&self) -> Option<View> {
        (self.mode == Mode::Typing).then(|| self.typing.typist.view())
    }

    /// Takes in something that happened outside the controller.
    pub fn happened(&mut self, news: News) -> Decision {
        let mut out = Decision::default();
        match news {
            News::PadBack(pad) => {
                self.pad = pad;
                self.before = None;
                self.rested = Rested::default();
                self.off[OffReason::PadLost as usize] = false;
                if !matches!(self.mode, Mode::Off(_)) {
                    // Another controller took over; the first one's buttons
                    // will never be seen going up.
                    self.enter(Mode::Moving, &mut out);
                }
            }
            News::PadLost => {
                self.before = None;
                self.off[OffReason::PadLost as usize] = true;
            }
            News::Game(there) => self.off[OffReason::Game as usize] = there,
            News::Locked(locked) => self.off[OffReason::Locked as usize] = locked,
            News::OffOrOn => self.turn_off_or_on(),
            News::OtherWindow => {
                // Text must never land in the wrong app.
                if self.mode == Mode::Typing {
                    out.ask = self.typing.typist.start_fresh().ask;
                }
                return out;
            }
        }
        self.follow_off(&mut out);
        out
    }

    /// Takes in one reading, with how far the pad was tilted in degrees.
    pub fn step(&mut self, record: &PadRecord, tilted: Vec2, desk: &Desk<'_>) -> Decision {
        let mut out = Decision::default();
        let seen = self.rested.hide_held(record);
        let both = record.buttons.has(Button::Share) && record.buttons.has(Button::Options);
        let Some(mut before) = self.before else {
            // Held since before this controller was in use, so it means nothing.
            self.both_since_us = both.then_some(u64::MAX);
            self.before = Some(Before {
                time_us: record.time_us,
                buttons: record.buttons,
                left: Trigger::resume(record.left_trigger),
                right: Trigger::resume(record.right_trigger),
                spoiled: true,
            });
            return out;
        };
        let seconds = record.time_us.saturating_sub(before.time_us) as f32 / 1_000_000.0;
        let was_pressing = before.right.is_down() || before.buttons.has(Button::Bottom);
        let left = before.left.step(record.left_trigger, record.time_us);
        before.right.step(record.right_trigger, record.time_us);
        let pressing = before.right.is_down() || record.buttons.has(Button::Bottom);
        let now = Moment {
            record: &seen,
            dt: if seconds <= tune::LONGEST_GAP { seconds } else { 0.0 },
            tilted,
            pressed: record.buttons.newly_down(before.buttons),
            let_go: before.buttons.newly_down(record.buttons),
            press: (pressing != was_pressing).then_some(pressing),
            left_pressed: left == Edge::Down,
            left_down: before.left.is_down(),
            calm: before.right.steadies(record.time_us),
            has_gyro: self.pad.gyro,
        };
        if both {
            before.spoiled = true;
        } else if now.pressed.has(Button::Share) || now.pressed.has(Button::Options) {
            before.spoiled = false;
        }
        let may_act = !before.spoiled;
        before.time_us = record.time_us;
        before.buttons = record.buttons;
        self.before = Some(before);

        if self.both_held_long(both, record.time_us) {
            self.turn_off_or_on();
            self.follow_off(&mut out);
            return out;
        }
        match self.mode {
            Mode::Off(_) => {}
            Mode::Moving => self.move_around(&now, may_act, desk, &mut out),
            Mode::Typing => self.type_on(&now, may_act, &mut out),
            Mode::Quick => {
                if now.let_go.has(Button::L1) {
                    self.enter(Mode::Moving, &mut out);
                } else {
                    self.quick.step(&now, &mut out.actions);
                }
            }
        }
        out
    }

    /// Takes in an answer from the word guesser.
    pub fn answer(&mut self, guess: Guess) -> Decision {
        let mut out = Decision::default();
        if self.mode == Mode::Typing {
            let edits = self.typing.typist.answer(guess);
            take_edits(edits, &mut out);
            if self.typing.typist.view().missed {
                out.actions.push(Action::Feel(Feel::Buzz));
            }
        }
        out
    }

    /// What the person asked for, from the controller or elsewhere.
    fn turn_off_or_on(&mut self) {
        if self.mode == Mode::Off(OffReason::Game) {
            // The person wants it in this game after all.
            self.off[OffReason::Game as usize] = false;
        } else {
            let person = &mut self.off[OffReason::Person as usize];
            *person = !*person;
            // Coming back on means on, whatever is in front.
            self.off[OffReason::Game as usize] &= *person;
        }
    }

    fn both_held_long(&mut self, both: bool, time_us: u64) -> bool {
        if !both {
            self.both_since_us = None;
            return false;
        }
        let since = *self.both_since_us.get_or_insert(time_us);
        if since == u64::MAX || time_us.saturating_sub(since) < tune::HOLD_FOR_OFF_US {
            return false;
        }
        // Done for this hold; the next one starts after both were let go.
        self.both_since_us = Some(u64::MAX);
        true
    }

    /// Goes to Off or comes back, as the reasons say.
    fn follow_off(&mut self, out: &mut Decision) {
        // Losing the controller explains the rest, so it is named first.
        let reason = [OffReason::PadLost, OffReason::Locked, OffReason::Person, OffReason::Game]
            .into_iter()
            .find(|r| self.off.get(*r as usize).copied().unwrap_or(false));
        match (reason, self.mode) {
            (Some(reason), Mode::Off(shown)) if reason == shown => {}
            (Some(reason), _) => self.enter(Mode::Off(reason), out),
            (None, Mode::Off(_)) => self.enter(Mode::Moving, out),
            (None, Mode::Moving | Mode::Typing | Mode::Quick) => {}
        }
    }

    /// Every change of mode lets go of everything first.
    fn enter(&mut self, mode: Mode, out: &mut Decision) {
        out.actions.push(Action::ReleaseAll);
        self.mode = mode;
        self.moving = Moving::default();
        self.quick = Quick::default();
        self.typing.arrows = Arrows::default();
        self.typing.tilted = 0.0;
        self.typing.typist.drop_input();
        self.rested = Rested::default();
        if let Some(before) = &mut self.before {
            before.spoiled = true;
        }
        if mode == Mode::Typing {
            self.typing.typist.set_method(self.usual_method());
            out.ask = self.typing.typist.start_fresh().ask;
        }
        let (r, g, b) = match mode {
            Mode::Off(_) => (90, 0, 0),
            Mode::Moving => (0, 60, 160),
            Mode::Typing => (0, 130, 40),
            Mode::Quick => (170, 90, 0),
        };
        out.actions.push(Action::Feel(Feel::Light(r, g, b)));
    }

    const fn usual_method(&self) -> Method {
        if self.pad.gyro { Method::GyroSwipe } else { Method::TwoSticks }
    }

    fn move_around(&mut self, now: &Moment<'_>, may_act: bool, desk: &Desk<'_>, out: &mut Decision) {
        if now.pressed.has(Button::Top) {
            self.enter(Mode::Typing, out);
            return;
        }
        if now.pressed.has(Button::L1) {
            self.enter(Mode::Quick, out);
            return;
        }
        self.moving.step(now, desk, &self.preferences, &mut out.actions);
        if may_act && now.let_go.has(Button::Share) {
            chord(&[PcKey::Windows], PcKey::PrintScreen, &mut out.actions);
        }
        if may_act && now.let_go.has(Button::Options) {
            chord(&[], PcKey::Windows, &mut out.actions);
        }
    }

    fn type_on(&mut self, now: &Moment<'_>, may_act: bool, out: &mut Decision) {
        if now.pressed.has(Button::Right) {
            self.enter(Mode::Moving, out);
            return;
        }
        if now.pressed.has(Button::LeftStick) {
            chord(&[PcKey::Windows], PcKey::Period, &mut out.actions);
        }
        if may_act && now.let_go.has(Button::Share) {
            chord(&[PcKey::Windows], PcKey::H, &mut out.actions);
        }
        if now.record.buttons.has(Button::L1) {
            let before = out.actions.len();
            self.typing.arrows.step(now.record, &mut out.actions);
            if out.actions.len() > before {
                // The cursor is somewhere else now, so the word before it is
                // no longer the one that was typed last.
                out.ask = self.typing.typist.start_fresh().ask;
            }
        }
        self.typing.follow_hands(now, self.pad);
        let before = self.typing.typist.lit_keys();
        let edits = self.typing.typist.step(now.record, now.tilted);
        take_edits(edits, out);
        let quiet_for_us = now.record.time_us.saturating_sub(self.ticked_us);
        if self.typing.typist.lit_keys() != before && quiet_for_us >= tune::TICK_EVERY_US {
            self.ticked_us = now.record.time_us;
            out.actions.push(Action::Feel(Feel::Tick));
        }
    }
}

fn take_edits(edits: Output, out: &mut Decision) {
    out.actions.extend(edits.actions.into_iter().map(Action::Edit));
    if edits.ask.is_some() {
        out.ask = edits.ask;
    }
}

impl Typing {
    /// Switches between tilting, sticks and touchpad to whatever the hands
    /// are using. Never in the middle of a press or a swipe.
    fn follow_hands(&mut self, now: &Moment<'_>, pad: PadAbilities) {
        if !self.typist.is_idle() {
            return;
        }
        let pushed = now.record.left_stick.length().max(now.record.right_stick.length());
        let touched = now.record.touches.iter().any(Option::is_some);
        if touched && pad.touchpad {
            self.tilted = 0.0;
            self.typist.set_method(Method::TouchpadSwipe);
        } else if pushed >= tune::STICKS_TAKE_OVER {
            self.tilted = 0.0;
            self.typist.set_method(Method::TwoSticks);
        } else if pad.gyro && pushed < tune::STICK_DEAD && now.tilted.is_finite() {
            self.tilted += now.tilted.length();
            if self.tilted >= tune::TILT_TAKES_OVER {
                self.typist.set_method(Method::GyroSwipe);
            }
        }
    }
}

#[cfg(test)]
mod tests;
