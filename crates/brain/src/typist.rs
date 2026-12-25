//! Typing: aiming at keys, pressing them and swiping words.

use crate::aim;
use crate::repeat::Repeat;
use crate::text::{Composer, Offers, Shift, Slot};
use crate::trigger::{Edge, Trigger};
use keys::{Half, Key, Layer};
use model::tuning::typing as tune;
use model::{Button, ButtonSet, PadRecord, TextEdit, Vec2};
use words::{Guess, Press, Request};

/// The ways to type.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Method {
    /// Tilt to aim, press for each letter.
    GyroPress,
    /// Tilt to aim, hold and move to swipe whole words. Presses work too.
    GyroSwipe,
    /// Swipe whole words with a finger on the touchpad.
    TouchpadSwipe,
    /// Each stick picks keys on its own half.
    TwoSticks,
    /// The D-pad or left stick hops from key to key, as Windows' own
    /// controller keyboard does. The yardstick for the other ways.
    KeyByKey,
}

/// What one reading led to.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Output {
    /// Changes to the text, in order.
    pub actions: Vec<TextEdit>,
    /// A question for the word guesser. Replaces any unanswered one.
    pub ask: Option<Request>,
    /// When `ask` is about a swipe: the time that swipe began.
    pub swipe_began_us: Option<u64>,
}

/// Everything the screen needs to draw the keyboard.
#[derive(Clone, Debug, PartialEq)]
pub struct View {
    /// What the keys type right now.
    pub layer: Layer,
    /// The pointer, in key widths. `None` when there is nothing to point.
    pub pointer: Option<Vec2>,
    /// Highlighted keys: one for a pointer, one per thumb for sticks.
    pub lit: Vec<Key>,
    /// The swipe being made.
    pub trail: Vec<Vec2>,
    /// Guesses on show.
    pub offers: Offers,
    /// Capitals.
    pub shift: Shift,
    /// The pointer is frozen by the left trigger.
    pub frozen: bool,
    /// The last swipe matched no word.
    pub missed: bool,
}

#[derive(Clone, Debug, PartialEq)]
enum Step {
    Aiming,
    /// A letter is held down. It may still become a swipe.
    Pressing {
        key: Key,
        from: Vec2,
    },
    Swiping,
    /// The press or touch has done its work; waiting for it to end.
    Spent,
}

/// Typing with one controller.
#[derive(Clone, Debug)]
pub struct Typist {
    method: Method,
    keys_per_degree: f32,
    pointer: Vec2,
    hover: Key,
    thumbs: [Key; 2],
    /// The finger that is followed. Another one waits until it is lifted.
    finger: Option<usize>,
    step: Step,
    trail: Vec<Vec2>,
    trail_step: f32,
    text: Composer,
    symbols: bool,
    frozen: bool,
    before: Option<Before>,
    erasing: Repeat<()>,
    began_us: u64,
    hop: Repeat<(i8, i8)>,
}

/// How the pad looked in the last reading.
#[derive(Clone, Copy, Debug)]
struct Before {
    buttons: ButtonSet,
    left: Trigger,
    right: Trigger,
    /// Options was pressed together with Share, so it is not Enter.
    options_spoiled: bool,
}

fn keys_per_degree(aim_speed: usize) -> f32 {
    let last = tune::DEGREES_PER_KEY.len() - 1;
    1.0 / tune::DEGREES_PER_KEY.get(aim_speed.min(last)).copied().unwrap_or(1.0)
}

impl Typist {
    /// Starts with an empty text and the pointer in the middle.
    /// `aim_speed` picks from [`tune::DEGREES_PER_KEY`].
    #[must_use]
    pub fn new(method: Method, aim_speed: usize) -> Self {
        Self {
            method,
            keys_per_degree: keys_per_degree(aim_speed),
            pointer: keys::middle(),
            hover: keys::nearest(keys::middle()),
            thumbs: [keys::home(Half::Left), keys::home(Half::Right)],
            finger: None,
            step: Step::Aiming,
            trail: Vec::new(),
            trail_step: tune::TRAIL_STEP,
            text: Composer::default(),
            symbols: false,
            frozen: false,
            before: None,
            erasing: Repeat::default(),
            began_us: 0,
            hop: Repeat::default(),
        }
    }

    /// Changes how far tilting moves the pointer.
    pub fn set_aim_speed(&mut self, aim_speed: usize) {
        self.keys_per_degree = keys_per_degree(aim_speed);
    }

    /// Changes how the keys are aimed at. The text stays.
    pub fn set_method(&mut self, method: Method) {
        if self.method != method {
            self.method = method;
            self.step = Step::Aiming;
            self.trail.clear();
            self.finger = None;
            self.frozen = false;
            self.find_hover();
        }
    }

    /// True between presses and swipes.
    #[must_use]
    pub fn is_idle(&self) -> bool {
        self.step == Step::Aiming && self.finger.is_none()
    }

    /// The highlighted keys: one for a pointer, one for each thumb.
    #[must_use]
    pub fn lit_keys(&self) -> [Option<Key>; 2] {
        match self.method {
            Method::GyroPress | Method::GyroSwipe | Method::KeyByKey => [Some(self.hover), None],
            Method::TouchpadSwipe => [self.finger.is_some().then_some(self.hover), None],
            Method::TwoSticks => self.thumbs.map(Some),
        }
    }

    /// Forgets the text and any half-made swipe. Buttons held right now do
    /// nothing until they are let go.
    pub fn start_fresh(&mut self) -> Output {
        let mut out = Output::default();
        self.drop_input();
        self.text.start_fresh(&mut out);
        out
    }

    /// Lets go of everything, as when the controller goes away.
    pub fn drop_input(&mut self) {
        self.before = None;
        self.step = Step::Aiming;
        self.trail.clear();
        self.finger = None;
        self.erasing = Repeat::default();
        self.symbols = false;
        self.frozen = false;
    }

    /// Takes in one reading, with how far the aim moved in degrees.
    pub fn step(&mut self, record: &PadRecord, moved: Vec2) -> Output {
        let mut out = Output::default();
        let Some(mut before) = self.before else {
            self.before = Some(Before {
                buttons: record.buttons,
                left: Trigger::resume(record.left_trigger),
                right: Trigger::resume(record.right_trigger),
                options_spoiled: true,
            });
            return out;
        };
        let pressed = record.buttons.newly_down(before.buttons);
        let let_go = before.buttons.newly_down(record.buttons);
        let left = before.left.step(record.left_trigger, record.time_us);
        let was_pressing = before.right.is_down() || before.buttons.has(Button::Bottom);
        before.right.step(record.right_trigger, record.time_us);

        self.symbols = record.buttons.has(Button::L1);
        self.edit(record, pressed, &mut out);
        let both = |b: ButtonSet| b.has(Button::Share) && b.has(Button::Options);
        if both(record.buttons) {
            before.options_spoiled = true;
        } else if pressed.has(Button::Options) {
            before.options_spoiled = false;
        }
        if let_go.has(Button::Options) && !before.options_spoiled {
            self.text.enter(&mut out);
        }

        // The bottom button and the right trigger are one and the same press.
        let press = match (was_pressing, before.right.is_down() || record.buttons.has(Button::Bottom)) {
            (false, true) => Edge::Down,
            (true, false) => Edge::Up,
            (false, false) | (true, true) => Edge::None,
        };

        match self.method {
            Method::GyroPress | Method::GyroSwipe => {
                self.frozen = before.left.is_down();
                let calm = before.right.steadies(record.time_us);
                self.aim_by_tilt(moved, calm, pressed);
                self.press_or_swipe(press, record.time_us, &mut out);
            }
            Method::TouchpadSwipe => {
                self.aim_by_finger(record, pressed, press, &mut out);
            }
            Method::TwoSticks => {
                let calm = [before.left.steadies(record.time_us), before.right.steadies(record.time_us)];
                self.aim_by_sticks(record, calm);
                let [left_key, right_key] = self.thumbs;
                if left == Edge::Down {
                    self.type_key(left_key, left_key.center(), &mut out);
                }
                if press == Edge::Down {
                    self.type_key(right_key, right_key.center(), &mut out);
                }
            }
            Method::KeyByKey => {
                let by = hop_direction(record);
                let by = self.hop.step(by, record.time_us, tune::HOP_AFTER_US, tune::HOP_EVERY_US);
                if let Some(by) = by {
                    self.hover = self.hover.beside(by.0, by.1);
                }
                if press == Edge::Down {
                    self.type_key(self.hover, self.hover.center(), &mut out);
                }
            }
        }
        before.buttons = record.buttons;
        self.before = Some(before);
        out
    }

    /// Takes in an answer from the word guesser.
    pub fn answer(&mut self, guess: Guess) -> Output {
        let mut out = Output::default();
        self.text.answer(guess, &mut out);
        if self.method != Method::KeyByKey {
            self.find_hover();
        }
        out
    }

    /// What to draw.
    #[must_use]
    pub fn view(&self) -> View {
        let pointer = match self.method {
            Method::GyroPress | Method::GyroSwipe => Some(self.pointer),
            Method::TouchpadSwipe => self.finger.is_some().then_some(self.pointer),
            Method::TwoSticks | Method::KeyByKey => None,
        };
        View {
            layer: self.layer(),
            pointer,
            lit: self.lit_keys().into_iter().flatten().collect(),
            trail: if self.step == Step::Swiping { self.trail.clone() } else { Vec::new() },
            offers: if self.method == Method::KeyByKey {
                Offers::default()
            } else {
                self.text.offers().clone()
            },
            shift: self.text.shift(),
            frozen: self.frozen,
            missed: self.text.missed(),
        }
    }

    fn layer(&self) -> Layer {
        match (self.symbols, self.text.shift()) {
            (true, _) => Layer::Symbols,
            (false, Shift::Off) => Layer::Letters,
            (false, Shift::Once | Shift::Caps) => Layer::Capitals,
        }
    }

    /// Buttons that change the text without aiming.
    fn edit(&mut self, record: &PadRecord, pressed: ButtonSet, out: &mut Output) {
        let erase = record.buttons.has(Button::Left).then_some(());
        if pressed.has(Button::Left) {
            self.text.backspace(out);
            self.erasing = Repeat::default();
            self.erasing.step(erase, record.time_us, tune::REPEAT_AFTER_US, tune::REPEAT_EVERY_US);
        } else if self.erasing.is_running()
            && self
                .erasing
                .step(erase, record.time_us, tune::REPEAT_AFTER_US, tune::REPEAT_EVERY_US)
                .is_some()
        {
            self.text.repeat_backspace(out);
        }
        if pressed.has(Button::Top) {
            self.text.space(out);
        }
        if pressed.has(Button::R1) {
            self.text.cycle_shift();
        }
        // Key by key, the D-pad moves instead of picking.
        if self.symbols || self.method == Method::KeyByKey {
            return;
        }
        for (button, slot) in
            [(Button::DpadLeft, Slot::Left), (Button::Up, Slot::Middle), (Button::DpadRight, Slot::Right)]
        {
            if pressed.has(button) {
                self.text.pick(slot, out);
            }
        }
        if pressed.has(Button::Down) {
            self.text.undo(out);
        }
    }

    fn aim_by_tilt(&mut self, moved: Vec2, calm: bool, pressed: ButtonSet) {
        if pressed.has(Button::RightStick) {
            self.pointer = keys::middle();
        }
        if !self.frozen && moved.is_finite() {
            let share = if calm { tune::STEADY_SHARE } else { 1.0 };
            self.pointer = keys::keep_inside(self.pointer + moved * (self.keys_per_degree * share));
        }
        self.find_hover();
    }

    fn find_hover(&mut self) {
        let next = if self.symbols { None } else { self.text.next_letters() };
        self.hover = aim::hovered(self.pointer, Some(self.hover), next);
    }

    fn press_or_swipe(&mut self, press: Edge, now_us: u64, out: &mut Output) {
        match (&self.step, press) {
            (Step::Aiming, Edge::Down) if self.method == Method::GyroPress || self.symbols => {
                self.type_key(self.hover, self.pointer, out);
                self.step = Step::Spent;
            }
            (Step::Aiming, Edge::Down) => {
                self.start_trail(now_us);
                self.step = Step::Pressing { key: self.hover, from: self.pointer };
            }
            (Step::Pressing { key, from }, Edge::Up) => {
                let (key, from) = (*key, *from);
                self.type_key(key, from, out);
                self.step = Step::Aiming;
            }
            (Step::Pressing { from, .. }, _) => {
                if self.pointer.distance(*from) > tune::SWIPE_STARTS_AFTER {
                    self.step = Step::Swiping;
                }
                self.follow_trail();
            }
            (Step::Swiping, Edge::Up) => {
                self.follow_trail();
                self.finish_swipe(false, out);
                self.step = Step::Aiming;
            }
            (Step::Swiping, _) => self.follow_trail(),
            (Step::Spent, Edge::Up) => self.step = Step::Aiming,
            (Step::Aiming | Step::Spent, _) => {}
        }
    }

    fn aim_by_finger(&mut self, record: &PadRecord, pressed: ButtonSet, press: Edge, out: &mut Output) {
        let on_pad = |finger: usize| record.touches.get(finger).copied().flatten().map(|t| (finger, t.at));
        let finger = match self.finger {
            Some(followed) => on_pad(followed),
            None => on_pad(0).or_else(|| on_pad(1)),
        };
        let Some((finger, at)) = finger else {
            if self.finger.is_some()
                && self.step == Step::Swiping
                && self.trail_length() >= tune::TOUCH_SWIPE_LEAST
            {
                self.finish_swipe(true, out);
            }
            self.finger = None;
            self.step = Step::Aiming;
            self.trail.clear();
            return;
        };
        self.pointer = aim::touched(at);
        self.find_hover();
        if self.finger.is_none() {
            self.finger = Some(finger);
            self.start_trail(record.time_us);
            self.step = Step::Swiping;
        } else if self.step == Step::Swiping {
            self.follow_trail();
        }
        let clicked = pressed.has(Button::Touchpad) || press == Edge::Down;
        if clicked && (self.step != Step::Swiping || self.trail_length() < tune::TOUCH_SWIPE_LEAST) {
            self.type_key(self.hover, self.pointer, out);
            self.step = Step::Spent;
        }
    }

    fn aim_by_sticks(&mut self, record: &PadRecord, calm: [bool; 2]) {
        let sticks = [(Half::Left, record.left_stick), (Half::Right, record.right_stick)];
        for ((thumb, calm), (half, stick)) in self.thumbs.iter_mut().zip(calm).zip(sticks) {
            // Squeezing a trigger makes the thumb slip, so the key holds.
            if !calm {
                *thumb = aim::pointed(half, stick, *thumb);
            }
        }
    }

    fn type_key(&mut self, key: Key, at: Vec2, out: &mut Output) {
        self.text.letter(key.types(self.layer()), Press { at, key }, out);
    }

    fn start_trail(&mut self, now_us: u64) {
        self.began_us = now_us;
        self.trail_step = tune::TRAIL_STEP;
        self.trail.clear();
        self.trail.push(self.pointer);
    }

    fn follow_trail(&mut self) {
        if self.trail.last().is_some_and(|last| last.distance(self.pointer) < self.trail_step) {
            return;
        }
        if self.trail.len() >= tune::TRAIL_MOST {
            // Half as many points, and new ones as far apart as the old ones
            // now are. Otherwise the start would get thinner each time.
            let mut keep = false;
            self.trail.retain(|_| {
                keep = !keep;
                keep
            });
            self.trail_step *= 2.0;
        }
        self.trail.push(self.pointer);
    }

    fn trail_length(&self) -> f32 {
        self.trail.windows(2).map(|w| if let [a, b] = w { a.distance(*b) } else { 0.0 }).sum()
    }

    fn finish_swipe(&mut self, blind: bool, out: &mut Output) {
        let path = std::mem::take(&mut self.trail);
        self.text.swiped(path, blind, out);
        out.swipe_began_us = Some(self.began_us);
    }
}

/// Columns and rows that a pushed D-pad or stick asks to move.
fn hop_direction(record: &PadRecord) -> Option<(i8, i8)> {
    for (button, by) in [
        (Button::DpadLeft, (-1, 0)),
        (Button::DpadRight, (1, 0)),
        (Button::Up, (0, -1)),
        (Button::Down, (0, 1)),
    ] {
        if record.buttons.has(button) {
            return Some(by);
        }
    }
    let stick = record.left_stick;
    if !stick.is_finite() || stick.length() < tune::HOP_STICK {
        return None;
    }
    Some(if stick.x.abs() >= stick.y.abs() {
        (if stick.x < 0.0 { -1 } else { 1 }, 0)
    } else {
        (0, if stick.y < 0.0 { -1 } else { 1 })
    })
}

#[cfg(test)]
mod tests;
