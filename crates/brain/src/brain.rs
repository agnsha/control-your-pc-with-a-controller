//! The modes, and what moves between them.

use crate::habits::Habits;
use crate::layout::{Does, Layout, WHEEL, Way};
use crate::lock_on::smallest;
use crate::moving::{
    Arrows, Asked, Browsed, Browsing, Carried, Carrying, Moment, Moving, Pick, Picking, Quick, chord,
    shortcut,
};
use crate::shortcut::Shortcut;
use crate::trigger::{Edge, Trigger};
use crate::typist::{Method, Output, Typist, View};
use model::tuning::{habits as habit, moving as tune};
use model::{Action, Area, Button, ButtonSet, Feel, MenuStep, PadAbilities, PadRecord, PcKey, Target, Vec2};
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
    /// Tells the program in front from others. Zero when it isn't known.
    pub program: u64,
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
    /// Windows types what the person says. Moving goes on, and some buttons
    /// help with the text.
    Writing {
        /// It should be hearing the person now.
        listening: bool,
    },
    /// Going along a row to pick from.
    Picking(Row),
    /// The sticks move and size the window in front.
    Carrying,
    /// The quick menu is open, and nothing else reaches the PC.
    Menu,
}

/// Something to pick from, shown by Windows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    /// All open windows.
    Windows,
    /// The apps on the taskbar.
    Taskbar,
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
    /// Speaking began or stopped being heard.
    Listening(bool),
    /// What was said is still being written down, so speaking is not over.
    StillWriting,
    /// The person asked for off, or for on again, from outside the controller.
    OffOrOn,
}

/// What the person can set.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Preferences {
    /// Place in the list of aim speeds, from 0.
    pub aim_speed: usize,
    /// A flick of the stick jumps to a button.
    pub lock_on: bool,
    /// Times the usual speed of the pointer with the stick.
    pub pointer_speed: f32,
    /// Times the usual speed of scrolling.
    pub scroll_speed: f32,
    /// How much things pull at a pointer that comes to rest beside them, from
    /// 0, not at all, to 1.
    pub magnet: f32,
    /// Times the usual distance of a jump.
    pub reach: f32,
    /// Very fast flicks up and down open the windows and the taskbar.
    pub swipes: bool,
    /// Times the speed that such a flick needs.
    pub swipe_speed: f32,
    /// Holding L1 opens the quick wheel.
    pub wheel: bool,
    /// The slices of the quick wheel, clockwise from the top.
    pub slices: [Does; 8],
    /// Two fingers on the touchpad also zoom and go back and forward.
    pub gestures: bool,
    /// The arrows go from button to button.
    pub hop: bool,
    /// A page goes on gliding after the stick is let go.
    pub glide: bool,
    /// Shaking the right stick shows where the pointer is.
    pub find: bool,
    /// The app hears and types itself, in place of Windows voice typing.
    pub own_voice: bool,
    /// What the person most likely goes to next is shown, and
    /// [`Does::Middle`] goes there.
    pub next: bool,
    /// What the buttons do.
    pub layout: Layout,
    /// The person's own shortcuts.
    pub shortcuts: [Shortcut; 8],
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            aim_speed: model::tuning::typing::DEFAULT_AIM_SPEED,
            lock_on: true,
            pointer_speed: 1.0,
            scroll_speed: 1.0,
            magnet: 0.3,
            reach: 1.0,
            swipes: false,
            swipe_speed: 1.0,
            wheel: false,
            slices: WHEEL,
            gestures: false,
            hop: false,
            glide: false,
            find: false,
            own_voice: false,
            next: true,
            layout: Layout::default(),
            shortcuts: [Shortcut::Unset; 8],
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
    habits: Habits,
    pad: PadAbilities,
    /// Reasons to be off: person, pad lost, game, locked.
    off: [bool; 4],
    mode: Mode,
    moving: Moving,
    quick: Quick,
    picking: Picking,
    browsing: Browsing,
    /// When writing or picking was last used, or began.
    used_us: u64,
    began_us: u64,
    /// How fast the flick was that opened the row, if one did.
    swiped: Option<f32>,
    typing: Typing,
    before: Option<Before>,
    rested: Rested,
    both_since_us: Option<u64>,
    ticked_us: u64,
    carrying: Carrying,
    laser: bool,
    /// What the person most likely goes to next.
    next: Option<Target>,
    /// How often the person asked where the pointer is.
    searches: u32,
    /// What is heard now is a command.
    commanding: bool,
    refused: u32,
    reads: u32,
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
            habits: Habits::default(),
            pad: PadAbilities::default(),
            off: [false, true, false, false],
            mode: Mode::Off(OffReason::PadLost),
            moving: Moving::default(),
            quick: Quick::default(),
            picking: Picking::default(),
            browsing: Browsing::default(),
            used_us: 0,
            began_us: 0,
            swiped: None,
            typing: Typing {
                typist: Typist::new(Method::TwoSticks, preferences.aim_speed),
                arrows: Arrows::default(),
                tilted: 0.0,
            },
            before: None,
            rested: Rested::default(),
            both_since_us: None,
            ticked_us: 0,
            carrying: Carrying::default(),
            laser: false,
            next: None,
            searches: 0,
            commanding: false,
            refused: 0,
            reads: 0,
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

    /// The colour of this mode.
    #[must_use]
    pub const fn light(&self) -> Feel {
        match self.mode {
            Mode::Off(_) => Feel::Light(90, 0, 0),
            Mode::Moving => Feel::Light(0, 60, 160),
            Mode::Typing | Mode::Writing { .. } => Feel::Light(0, 130, 40),
            Mode::Quick | Mode::Picking(_) | Mode::Carrying | Mode::Menu => Feel::Light(170, 90, 0),
        }
    }

    /// What was learned from the person's clicks.
    #[must_use]
    pub const fn habits(&self) -> &Habits {
        &self.habits
    }

    /// Tells which day it is, in days since 1970, to count by.
    pub fn set_day(&mut self, day: u32) {
        self.habits.set_day(day);
    }

    /// Goes on with what was learned earlier, or with nothing.
    pub fn set_habits(&mut self, habits: Habits) {
        let day = self.habits.today();
        self.habits = habits;
        self.habits.set_day(day);
    }

    /// The person clicked with the real mouse. That tells what they click in
    /// this program, and nothing about their hand on the controller.
    pub fn mouse_clicked(&mut self, at: Vec2, desk: &Desk<'_>) {
        if let Some(target) = smallest(desk, at) {
            self.habits.clicked(desk, &target);
        }
    }

    /// The thing the pointer holds on to or is going to, for a moment after
    /// the stick was used.
    #[must_use]
    pub fn aim(&self) -> Option<Area> {
        self.before.and_then(|b| self.moving.aim(b.time_us))
    }

    /// Works out what the person most likely goes to next. This is for when
    /// the things on the screen have changed, and not for every reading.
    pub fn look_ahead(&mut self, desk: &Desk<'_>) {
        let before = self.next.take().map(|t| t.mark);
        if self.preferences.next && self.preferences.lock_on {
            let guess = self.habits.next_guess(desk).filter(|_| self.habits.is_worth_showing());
            let from = |t: &Target| {
                if Some(t.mark) == before { habit::SHOWN_UNTIL } else { habit::SHOWN_FROM }
            };
            self.next = guess.filter(|(t, sure)| *sure >= from(t)).map(|(target, _)| target);
        }
    }

    /// Where the person most likely goes next, when that is clear and the
    /// pointer is not there yet.
    #[must_use]
    pub fn next_guess(&self, pointer: Vec2) -> Option<Target> {
        let wanted = self.mode == Mode::Moving && self.preferences.next && self.preferences.lock_on;
        self.next.filter(|t| wanted && !t.area.contains(pointer))
    }

    /// A dot of light is on the pointer, for talks.
    #[must_use]
    pub const fn laser(&self) -> bool {
        self.laser && !matches!(self.mode, Mode::Off(_))
    }

    /// Goes up by one each time that the person shakes the stick to find the
    /// pointer.
    #[must_use]
    pub const fn searches(&self) -> u32 {
        self.searches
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
                // Opening the row brings its own window to the front, right
                // away. Later it means that something was picked with a mouse.
                let now_us = self.before.map_or(0, |b| b.time_us);
                let settled = now_us.saturating_sub(self.began_us) >= tune::ROW_OPENS_US;
                if matches!(self.mode, Mode::Picking(_) | Mode::Carrying) && settled {
                    self.enter(Mode::Moving, &mut out);
                }
                return out;
            }
            News::StillWriting => {
                self.used_us = self.before.map_or(0, |b| b.time_us);
                return out;
            }
            News::Listening(is) => {
                if let Mode::Writing { listening } = &mut self.mode {
                    *listening = is;
                    self.used_us = self.before.map_or(0, |b| b.time_us);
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
        let was_pulled = before.right.is_down();
        before.right.step(record.right_trigger, record.time_us);
        let pressing = before.right.is_down() || record.buttons.has(Button::Bottom);
        let now = Moment {
            record: &seen,
            dt: if seconds <= tune::LONGEST_GAP { seconds } else { 0.0 },
            tilted,
            pressed: record.buttons.newly_down(before.buttons),
            let_go: before.buttons.newly_down(record.buttons),
            press: (pressing != was_pressing).then_some(pressing),
            pull: (before.right.is_down() != was_pulled).then_some(before.right.is_down()),
            left_pressed: left == Edge::Down,
            left_down: before.left.is_down(),
            calm: before.right.steadies(record.time_us),
            has_gyro: self.pad.gyro,
            next: self.next_guess(desk.pointer),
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
            Mode::Moving | Mode::Writing { .. } => self.move_around(&now, may_act, desk, &mut out),
            Mode::Picking(_) => self.pick(&now, &mut out),
            Mode::Typing => self.type_on(&now, may_act, &mut out),
            Mode::Carrying => self.carry(&now, desk, &mut out),
            Mode::Menu => self.browse(&now, &mut out),
            Mode::Quick => {
                if now.let_go.has(Button::L1) {
                    let picked =
                        self.quick.slice().and_then(|slice| self.preferences.slices.get(slice)).copied();
                    self.enter(Mode::Moving, &mut out);
                    if let Some(does) = picked {
                        self.perform(does, desk.screen, &mut out);
                    }
                } else {
                    self.quick.step(&now, &mut out.actions);
                }
            }
        }
        if out.actions.iter().any(|a| matches!(a, Action::Down(PcKey::MouseLeft | PcKey::MouseRight))) {
            // It may have changed everything. The next look will tell.
            self.next = None;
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
            (
                None,
                Mode::Moving
                | Mode::Typing
                | Mode::Quick
                | Mode::Writing { .. }
                | Mode::Picking(_)
                | Mode::Carrying
                | Mode::Menu,
            ) => {}
        }
    }

    /// Every change of mode lets go of everything first.
    fn enter(&mut self, mode: Mode, out: &mut Decision) {
        // Windows must not go on typing what is said later. While the PC is
        // locked it does not listen, and can't be told anything.
        // With the app's own engine there is nothing to tell Windows.
        let windows_hears = !self.preferences.own_voice;
        if windows_hears
            && self.mode == (Mode::Writing { listening: true })
            && mode != Mode::Off(OffReason::Locked)
        {
            chord(&[PcKey::Windows], PcKey::H, &mut out.actions);
        }
        out.actions.push(Action::ReleaseAll);
        if self.mode == Mode::Menu && mode != Mode::Menu {
            out.actions.push(Action::Menu(MenuStep::Close));
        }
        if mode == Mode::Menu {
            out.actions.push(Action::Menu(MenuStep::Open));
        }
        self.mode = mode;
        self.moving = Moving::default();
        self.quick = Quick::default();
        self.picking = Picking::default();
        self.browsing = Browsing::default();
        self.carrying = Carrying::default();
        self.laser &= !matches!(mode, Mode::Off(_));
        self.swiped = None;
        let now_us = self.before.map_or(0, |b| b.time_us);
        (self.used_us, self.began_us) = (now_us, now_us);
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
        out.actions.push(Action::Feel(self.light()));
    }

    const fn usual_method(&self) -> Method {
        if self.pad.gyro { Method::GyroSwipe } else { Method::TwoSticks }
    }

    fn move_around(&mut self, now: &Moment<'_>, may_act: bool, desk: &Desk<'_>, out: &mut Decision) {
        if now.pressed.has(Button::L1) && self.preferences.wheel {
            self.enter(Mode::Quick, out);
            return;
        }
        let writing = matches!(self.mode, Mode::Writing { .. });
        let before = out.actions.len();
        let asked = self.moving.step(
            now,
            desk,
            &self.preferences,
            &mut self.habits,
            may_act,
            writing,
            &mut out.actions,
        );
        match asked {
            Some(Asked::Speak) => self.speak(out),
            Some(Asked::Command) => self.command(out),
            Some(Asked::Read) => self.reads = self.reads.wrapping_add(1),
            Some(Asked::Keyboard) => {
                self.enter(Mode::Typing, out);
            }
            Some(Asked::Row(row, speed)) => {
                self.open_row(row, out);
                self.swiped = speed;
            }
            Some(Asked::Done) => {
                self.enter(Mode::Moving, out);
            }
            Some(Asked::Laser) => self.switch_laser(out),
            Some(Asked::Carry) => self.enter(Mode::Carrying, out),
            Some(Asked::Menu) => self.enter(Mode::Menu, out),
            Some(Asked::Find) => self.searches = self.searches.wrapping_add(1),
            None => {
                let time_us = now.record.time_us;
                if out.actions.len() > before || now.record.buttons != ButtonSet::EMPTY {
                    self.used_us = time_us;
                }
                let idle = time_us.saturating_sub(self.used_us) >= tune::WRITING_CLOSES_US;
                if self.mode == (Mode::Writing { listening: false }) && idle {
                    self.enter(Mode::Moving, out);
                }
            }
        }
    }

    /// Is the left button held by drag lock?
    #[must_use]
    pub const fn dragging(&self) -> bool {
        self.moving.dragging()
    }

    /// Does what a slice of the wheel stands for.
    fn perform(&mut self, does: Does, screen: Area, out: &mut Decision) {
        match (does.way(), does) {
            (Way::Press(held, key), _) => chord(held, key, &mut out.actions),
            (Way::Shortcut(which), _) => shortcut(which, &self.preferences.shortcuts, &mut out.actions),
            (Way::Special, Does::NextScreen) => out.actions.push(Action::NextScreen),
            (Way::Special, Does::Windows) => self.open_row(Row::Windows, out),
            (Way::Special, Does::Taskbar) => self.open_row(Row::Taskbar, out),
            (Way::Special, Does::Laser) => self.switch_laser(out),
            (Way::Special, Does::Carry) => self.enter(Mode::Carrying, out),
            (Way::Special, Does::Speak) => self.speak(out),
            (Way::Special, Does::SayCommand) => self.command(out),
            (Way::Special, Does::ReadAloud) => self.reads = self.reads.wrapping_add(1),
            (Way::Special, Does::Keyboard) => self.enter(Mode::Typing, out),
            (Way::Special, Does::Escape) => chord(&[], PcKey::Escape, &mut out.actions),
            (Way::Special, Does::Erase) => chord(&[], PcKey::Backspace, &mut out.actions),
            (Way::Special, Does::Middle) => out.actions.push(Action::MoveTo(screen.middle())),
            (Way::Special, Does::QuickMenu) => self.enter(Mode::Menu, out),
            (Way::Special, Does::DragLock) => {
                let now_us = self.before.map_or(0, |b| b.time_us);
                self.moving.drag_lock(now_us, &mut out.actions);
            }
            (Way::Special, Does::CloseWindow) => out.actions.push(Action::CloseWindow),
            (Way::Hold(key), _) => chord(&[], key, &mut out.actions),
            (Way::Special, _) => {}
        }
    }

    /// The slice of the quick wheel that is chosen now.
    #[must_use]
    pub fn slice(&self) -> Option<usize> {
        if self.mode == Mode::Quick { self.quick.slice() } else { None }
    }

    /// The same button starts and stops speaking.
    fn speak(&mut self, out: &mut Decision) {
        let listening = matches!(self.mode, Mode::Writing { listening: true });
        if matches!(self.mode, Mode::Writing { .. }) {
            self.used_us = self.before.map_or(0, |b| b.time_us);
            self.mode = Mode::Writing { listening: !listening };
            // Listening anew is for typing, whatever it was for last time.
            self.commanding &= listening;
        } else {
            self.commanding = false;
            self.enter(Mode::Writing { listening: true }, out);
        }
        if !self.preferences.own_voice {
            // Windows voice typing.
            chord(&[PcKey::Windows], PcKey::H, &mut out.actions);
        }
    }

    /// Listens for a command instead of words to type. Only the app's own
    /// voice typing can, so without it only the count of refusals goes up.
    fn command(&mut self, out: &mut Decision) {
        if !self.preferences.own_voice {
            self.refused = self.refused.wrapping_add(1);
            return;
        }
        let listening = matches!(self.mode, Mode::Writing { listening: true });
        // While it listens, the button only stops it.
        let commanding = !listening || self.commanding;
        self.speak(out);
        self.commanding = commanding;
    }

    /// What is heard now is a command, not words to type.
    #[must_use]
    pub const fn commanding(&self) -> bool {
        self.commanding
    }

    /// How often a command was asked for where none can be heard.
    #[must_use]
    pub const fn refused(&self) -> u32 {
        self.refused
    }

    /// How often reading aloud, or stopping it, was asked for.
    #[must_use]
    pub const fn reads(&self) -> u32 {
        self.reads
    }

    /// Does an action that was chosen in the quick menu or said by name. The
    /// line that was open for listening closes first.
    pub fn run(&mut self, does: Does, screen: Area) -> Decision {
        let mut out = Decision::default();
        if matches!(self.mode, Mode::Writing { .. }) {
            self.enter(Mode::Moving, &mut out);
        }
        if self.mode == Mode::Moving {
            self.perform(does, screen, &mut out);
        }
        out
    }

    fn switch_laser(&mut self, out: &mut Decision) {
        self.laser = !self.laser;
        out.actions.push(Action::Feel(Feel::Tick));
    }

    fn carry(&mut self, now: &Moment<'_>, desk: &Desk<'_>, out: &mut Decision) {
        let time_us = now.record.time_us;
        match self.carrying.step(now, desk.screen, &mut out.actions) {
            Carried::Waits if time_us.saturating_sub(self.used_us) < tune::ROW_CLOSES_US => {}
            Carried::Moved => self.used_us = time_us,
            Carried::Waits | Carried::Done => self.enter(Mode::Moving, out),
        }
    }

    /// While the menu is open every button works the menu and nothing else.
    fn browse(&mut self, now: &Moment<'_>, out: &mut Decision) {
        let time_us = now.record.time_us;
        // The button that opened it closes it again.
        let again = self.preferences.layout.each().any(|(button, does)| {
            now.pressed.has(button) && [does, self.preferences.layout.held(button)].contains(&Does::QuickMenu)
        });
        match self.browsing.step(now, &mut out.actions) {
            Browsed::Moved => {
                self.used_us = time_us;
                out.actions.push(Action::Feel(Feel::Tick));
            }
            Browsed::Chose => {
                self.enter(Mode::Moving, out);
            }
            Browsed::Waits if again || now.pressed.has(Button::Right) => self.enter(Mode::Moving, out),
            Browsed::Waits if time_us.saturating_sub(self.used_us) >= tune::MENU_CLOSES_US => {
                self.enter(Mode::Moving, out);
            }
            Browsed::Waits => {}
        }
    }

    fn open_row(&mut self, row: Row, out: &mut Decision) {
        self.enter(Mode::Picking(row), out);
        let key = match row {
            Row::Windows => PcKey::Tab,
            Row::Taskbar => PcKey::T,
        };
        chord(&[PcKey::Windows], key, &mut out.actions);
        out.actions.push(Action::Feel(Feel::Tick));
    }

    fn pick(&mut self, now: &Moment<'_>, out: &mut Decision) {
        // The pointer stays usable: a finger on the touchpad or the left
        // trigger means that the person wants it back.
        if now.record.touches.iter().any(Option::is_some) {
            self.enter(Mode::Moving, out);
            return;
        }
        match self.picking.step(now, &mut out.actions) {
            Pick::Moved => {
                self.used_us = now.record.time_us;
                out.actions.push(Action::Feel(Feel::Tick));
            }
            Pick::Picked => self.enter(Mode::Moving, out),
            Pick::Left => {
                let soon = now.record.time_us.saturating_sub(self.began_us) < habit::MISTAKE_US;
                if let Some(speed) = self.swiped.filter(|_| soon) {
                    self.habits.not_a_swipe(speed);
                }
                self.enter(Mode::Moving, out);
            }
            Pick::Waits if now.record.time_us.saturating_sub(self.used_us) >= tune::ROW_CLOSES_US => {
                self.enter(Mode::Moving, out);
            }
            Pick::Waits => {}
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
