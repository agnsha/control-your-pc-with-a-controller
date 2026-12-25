//! Turns decisions into single key strokes. No Windows here, so all of it
//! can be tested anywhere.

use model::tuning::sending as tune;
use model::{Action, PcKey, TextEdit, Vec2};
use std::collections::BTreeSet;

/// The smallest things that can be sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stroke {
    /// A key or mouse button goes down (`true`) or up.
    Key(PcKey, bool),
    /// Half or all of a letter, as Windows counts letters.
    Letter(u16, bool),
    /// The Backspace key.
    Backspace(bool),
    /// The pointer goes to this pixel of the desktop.
    MoveTo(i32, i32),
    /// The wheel turns; 120 is a notch, and up is positive.
    Wheel(i32),
    /// The wheel is pushed sideways; right is positive.
    WheelSideways(i32),
}

/// Where strokes go.
pub trait Outlet {
    /// Sends all of them at once, with nothing from elsewhere in between.
    /// Answers how many arrived: none of them while the PC is locked.
    fn send(&mut self, strokes: &[Stroke]) -> usize;
    /// Where the pointer is, in pixels of the desktop.
    fn pointer(&self) -> Option<(i32, i32)>;
    /// Moves the window in front and makes it larger, both in pixels.
    fn carry_window(&mut self, by: (i32, i32), grow: (i32, i32));
    /// Asks the window in front to close, as its cross does, so it can still
    /// ask about unsaved work. Never the desktop or the taskbar.
    fn close_window(&mut self) {}
}

/// Carries out decisions and remembers what is down.
#[derive(Debug)]
pub struct Sender<O: Outlet> {
    outlet: O,
    held: BTreeSet<PcKey>,
    /// Keys that were let go while nothing could be sent. Windows still
    /// thinks they are down, so they are let go again as soon as it works.
    owed: BTreeSet<PcKey>,
    /// Keys that were down when a window came to the front that swallows
    /// everything without a word.
    in_doubt: BTreeSet<PcKey>,
    /// The pixel the pointer was put on last, and the part of a pixel that
    /// was left over, so slow movements add up.
    put: Option<((i32, i32), Vec2)>,
    /// The pixel before that. Windows can take a moment to follow.
    before: Option<(i32, i32)>,
    wheel: Vec2,
    batch: Vec<Stroke>,
}

impl<O: Outlet> Sender<O> {
    /// Nothing is down at the start.
    pub const fn new(outlet: O) -> Self {
        Self {
            outlet,
            held: BTreeSet::new(),
            owed: BTreeSet::new(),
            in_doubt: BTreeSet::new(),
            put: None,
            before: None,
            wheel: Vec2::ZERO,
            batch: Vec::new(),
        }
    }

    /// Where the pointer is, down to parts of a pixel.
    pub fn pointer(&mut self) -> Vec2 {
        let is = self.outlet.pointer();
        match (is, self.put) {
            (Some(is), Some((put, rest))) if is == put || Some(is) == self.before => middle(put) + rest,
            // A real mouse moved it, or a screen edge stopped it.
            (Some(is), _) => {
                self.put = Some((is, Vec2::ZERO));
                self.before = None;
                middle(is)
            }
            // Windows can't say, as while the PC is locked.
            (None, put) => put.map_or(Vec2::ZERO, |(p, rest)| middle(p) + rest),
        }
    }

    /// Keys and mouse buttons that are down.
    #[must_use]
    pub const fn held(&self) -> &BTreeSet<PcKey> {
        &self.held
    }

    /// Does everything asked for, in order.
    pub fn carry_out(&mut self, actions: &[Action]) {
        self.make_up();
        let mut at = None;
        for action in actions {
            match action {
                Action::Edit(edit) => self.edit(edit),
                Action::MoveBy(by) => {
                    let from = at.unwrap_or_else(|| self.pointer());
                    at = Some(from + *by);
                }
                Action::MoveTo(to) => at = Some(*to),
                Action::Scroll(by) => self.scroll(*by),
                Action::Down(key) => {
                    self.put_pointer(at.take());
                    if self.held.insert(*key) {
                        self.batch.push(Stroke::Key(*key, true));
                    }
                }
                Action::Up(key) => {
                    self.put_pointer(at.take());
                    if self.held.remove(key) {
                        self.batch.push(Stroke::Key(*key, false));
                    }
                }
                Action::ReleaseAll => self.let_go(),
                // Both are the app's job.
                Action::Open(_) | Action::NextScreen | Action::Menu(_) => {}
                Action::CloseWindow => self.outlet.close_window(),
                // The reader does this one.
                Action::Window { by, grow } => {
                    let whole = |v: Vec2| (v.x as i32, v.y as i32);
                    self.outlet.carry_window(whole(*by), whole(*grow));
                }
                Action::Feel(_) => {}
            }
        }
        self.put_pointer(at);
        self.flush();
    }

    /// Lets go of what could not be let go before.
    pub fn make_up(&mut self) {
        if !self.owed.is_empty() {
            let ups: Vec<Stroke> =
                self.owed.difference(&self.held).map(|key| Stroke::Key(*key, false)).collect();
            if self.outlet.send(&ups) == ups.len() {
                self.owed.clear();
            }
        }
    }

    /// Tells whether the window in front swallows strokes. Afterwards, what
    /// was let go there is let go again.
    pub fn out_of_reach(&mut self, is: bool) {
        if is {
            self.in_doubt.extend(&self.held);
        } else {
            self.owed.append(&mut self.in_doubt);
        }
    }

    /// Lets go of keys that another process has left down.
    pub fn let_go_of(&mut self, left_down: &BTreeSet<PcKey>) {
        self.held.extend(left_down);
        self.release_all();
    }

    /// Lets go of everything.
    pub fn release_all(&mut self) {
        self.let_go();
        self.flush();
    }

    fn let_go(&mut self) {
        let held = std::mem::take(&mut self.held);
        self.batch.extend(held.into_iter().map(|key| Stroke::Key(key, false)));
        self.wheel = Vec2::ZERO;
    }

    fn put_pointer(&mut self, to: Option<Vec2>) {
        let Some(to) = to.filter(|p| p.is_finite()) else { return };
        let pixel = (to.x.floor() as i32, to.y.floor() as i32);
        let before = self.put;
        let moved = before.is_none_or(|(before, _)| before != pixel);
        self.put = Some((pixel, to - middle(pixel)));
        if moved {
            self.before = before.map(|(pixel, _)| pixel);
            self.batch.push(Stroke::MoveTo(pixel.0, pixel.1));
        }
    }

    fn scroll(&mut self, notches: Vec2) {
        if !notches.is_finite() {
            return;
        }
        let full = notches * tune::NOTCH;
        // Turning back must not first undo the part that was left over.
        let add = |left: f32, new: f32| if left * new < 0.0 { new } else { left + new };
        self.wheel = Vec2::new(add(self.wheel.x, full.x), add(self.wheel.y, full.y));
        let steps = |left: f32| (left / tune::WHEEL_STEP).trunc() * tune::WHEEL_STEP;
        let (x, y) = (steps(self.wheel.x), steps(self.wheel.y));
        self.wheel = Vec2::new(self.wheel.x - x, self.wheel.y - y);
        if y != 0.0 {
            // Windows counts up as positive.
            self.batch.push(Stroke::Wheel(-y as i32));
        }
        if x != 0.0 {
            self.batch.push(Stroke::WheelSideways(x as i32));
        }
    }

    fn edit(&mut self, edit: &TextEdit) {
        match edit {
            TextEdit::Type(text) => {
                for unit in text.encode_utf16() {
                    self.batch.extend([Stroke::Letter(unit, true), Stroke::Letter(unit, false)]);
                }
            }
            TextEdit::Erase(count) => {
                for _ in 0..*count {
                    self.batch.extend([Stroke::Backspace(true), Stroke::Backspace(false)]);
                }
            }
            TextEdit::Enter => {
                self.batch.extend([Stroke::Key(PcKey::Enter, true), Stroke::Key(PcKey::Enter, false)]);
            }
        }
    }

    fn flush(&mut self) {
        if !self.batch.is_empty() {
            let arrived = self.outlet.send(&self.batch);
            let mut never_down = BTreeSet::new();
            for stroke in self.batch.iter().skip(arrived) {
                let Stroke::Key(key, down) = *stroke else { continue };
                if down {
                    self.held.remove(&key);
                    never_down.insert(key);
                } else if !never_down.contains(&key) {
                    self.owed.insert(key);
                }
            }
            self.batch.clear();
        }
    }
}

impl<O: Outlet> Drop for Sender<O> {
    fn drop(&mut self) {
        self.release_all();
    }
}

fn middle(pixel: (i32, i32)) -> Vec2 {
    Vec2::new(pixel.0 as f32 + 0.5, pixel.1 as f32 + 0.5)
}

/// People who swapped the mouse buttons mean the main one, wherever it is.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn as_set_up(stroke: Stroke, swapped: bool) -> Stroke {
    match (swapped, stroke) {
        (true, Stroke::Key(PcKey::MouseLeft, down)) => Stroke::Key(PcKey::MouseRight, down),
        (true, Stroke::Key(PcKey::MouseRight, down)) => Stroke::Key(PcKey::MouseLeft, down),
        (_, stroke) => stroke,
    }
}

/// Windows wants pointer places as a share of the desktop, 0 to 65535. This
/// is the smallest share that Windows turns back into the same pixel.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn share_of(pixel: i32, start: i32, length: i32) -> i32 {
    let length = i64::from(length.max(1));
    let from_start = (i64::from(pixel) - i64::from(start)).clamp(0, length - 1);
    ((from_start * 65_536 + length - 1) / length) as i32
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[derive(Default)]
    struct Desk {
        sent: Vec<Stroke>,
        batches: usize,
        locked: bool,
        pointer: (i32, i32),
        carried: Vec<((i32, i32), (i32, i32))>,
    }

    #[derive(Clone, Default)]
    struct Pretend(Rc<RefCell<Desk>>);

    impl Outlet for Pretend {
        fn send(&mut self, strokes: &[Stroke]) -> usize {
            let mut desk = self.0.borrow_mut();
            if desk.locked {
                return 0;
            }
            desk.batches += 1;
            desk.sent.extend_from_slice(strokes);
            for stroke in strokes {
                if let Stroke::MoveTo(x, y) = stroke {
                    // The screen ends at 100.
                    desk.pointer = (*x.min(&99), *y);
                }
            }
            strokes.len()
        }
        fn carry_window(&mut self, by: (i32, i32), grow: (i32, i32)) {
            self.0.borrow_mut().carried.push((by, grow));
        }
        fn pointer(&self) -> Option<(i32, i32)> {
            Some(self.0.borrow().pointer)
        }
    }

    fn rig() -> (Sender<Pretend>, Pretend) {
        let desk = Pretend::default();
        (Sender::new(desk.clone()), desk)
    }

    fn sent(desk: &Pretend) -> Vec<Stroke> {
        std::mem::take(&mut desk.0.borrow_mut().sent)
    }

    #[test]
    fn slow_movements_add_up_to_whole_pixels() {
        let (mut sender, desk) = rig();
        for _ in 0..100 {
            sender.carry_out(&[Action::MoveBy(Vec2::new(0.1, 0.0))]);
        }
        assert_eq!(desk.0.borrow().pointer.0, 10);
        assert!(sent(&desk).len() <= 11, "nothing is sent for less than a pixel");
    }

    #[test]
    fn windows_being_a_moment_behind_does_not_slow_the_pointer() {
        let (mut sender, desk) = rig();
        sender.carry_out(&[Action::MoveBy(Vec2::new(5.0, 0.0))]);
        desk.0.borrow_mut().pointer = (0, 0);
        sender.carry_out(&[Action::MoveBy(Vec2::new(5.0, 0.0))]);
        assert_eq!(desk.0.borrow().pointer.0, 10);
    }

    #[test]
    fn a_real_mouse_and_the_screen_edge_are_respected() {
        let (mut sender, desk) = rig();
        sender.carry_out(&[Action::MoveBy(Vec2::new(500.0, 0.0))]);
        assert_eq!(sender.pointer().x, 99.5);
        // Straight back, without first undoing what went past the edge.
        sender.carry_out(&[Action::MoveBy(Vec2::new(-1.0, 0.0))]);
        assert_eq!(desk.0.borrow().pointer.0, 98);
        desk.0.borrow_mut().pointer = (40, 7);
        sender.carry_out(&[Action::MoveBy(Vec2::new(1.0, 0.0))]);
        assert_eq!(desk.0.borrow().pointer, (41, 7));
    }

    #[test]
    fn a_window_is_carried_in_whole_pixels() {
        let (mut sender, desk) = rig();
        sender.carry_out(&[Action::Window { by: Vec2::new(3.0, -2.0), grow: Vec2::ZERO }]);
        assert_eq!(desk.0.borrow().carried, [((3, -2), (0, 0))]);
    }

    #[test]
    fn the_pointer_is_in_place_before_the_click() {
        let (mut sender, desk) = rig();
        sender.carry_out(&[
            Action::MoveTo(Vec2::new(30.0, 20.0)),
            Action::Down(PcKey::MouseLeft),
            Action::Up(PcKey::MouseLeft),
        ]);
        let click = |down| Stroke::Key(PcKey::MouseLeft, down);
        assert_eq!(sent(&desk), [Stroke::MoveTo(30, 20), click(true), click(false)]);
        assert_eq!(desk.0.borrow().batches, 1);
    }

    #[test]
    fn letters_go_out_as_windows_counts_them() {
        let (mut sender, desk) = rig();
        sender.carry_out(&[Action::Edit(TextEdit::Type("é😀".into()))]);
        let units: Vec<u16> = sent(&desk)
            .iter()
            .filter_map(|s| if let Stroke::Letter(unit, true) = s { Some(*unit) } else { None })
            .collect();
        assert_eq!(String::from_utf16(&units).unwrap(), "é😀");
        sender.carry_out(&[Action::Edit(TextEdit::Erase(3)), Action::Edit(TextEdit::Enter)]);
        assert_eq!(sent(&desk).len(), 8);
    }

    #[test]
    fn the_wheel_turns_in_small_steps_and_loses_nothing() {
        let (mut sender, desk) = rig();
        for _ in 0..100 {
            sender.carry_out(&[Action::Scroll(Vec2::new(0.0, 0.07))]);
        }
        let turned: Vec<i32> = sent(&desk)
            .iter()
            .filter_map(|s| if let Stroke::Wheel(by) = s { Some(*by) } else { None })
            .collect();
        assert!(turned.iter().all(|t| *t < 0 && t % 30 == 0), "{turned:?}");
        assert!((-840..=-810).contains(&turned.iter().sum::<i32>()), "{turned:?}");
        sender.carry_out(&[Action::Scroll(Vec2::new(1.0, -0.25))]);
        assert_eq!(sent(&desk), [Stroke::Wheel(30), Stroke::WheelSideways(120)]);
    }

    #[test]
    fn everything_is_let_go_at_the_end() {
        let (mut sender, desk) = rig();
        sender.carry_out(&[Action::Down(PcKey::Alt), Action::Down(PcKey::Alt), Action::Down(PcKey::Shift)]);
        assert_eq!(sent(&desk).len(), 2, "a held key is not pressed again");
        drop(sender);
        let up: BTreeSet<PcKey> = sent(&desk)
            .iter()
            .filter_map(|s| if let Stroke::Key(k, false) = s { Some(*k) } else { None })
            .collect();
        assert_eq!(up, BTreeSet::from([PcKey::Alt, PcKey::Shift]));
    }

    #[test]
    fn keys_of_a_crashed_app_can_be_let_go() {
        let (mut sender, desk) = rig();
        sender.let_go_of(&BTreeSet::from([PcKey::MouseLeft]));
        assert_eq!(sent(&desk), [Stroke::Key(PcKey::MouseLeft, false)]);
    }

    #[test]
    fn what_could_not_be_let_go_is_let_go_later() {
        let (mut sender, desk) = rig();
        sender.carry_out(&[Action::Down(PcKey::MouseLeft), Action::Down(PcKey::Alt)]);
        desk.0.borrow_mut().locked = true;
        sender.carry_out(&[Action::ReleaseAll]);
        assert!(sender.held().is_empty());
        sender.carry_out(&[]);
        sent(&desk);
        desk.0.borrow_mut().locked = false;
        sender.carry_out(&[Action::Down(PcKey::Alt)]);
        let key = |key, down| Stroke::Key(key, down);
        assert_eq!(
            sent(&desk),
            [key(PcKey::MouseLeft, false), key(PcKey::Alt, false), key(PcKey::Alt, true)]
        );
        sender.make_up();
        assert_eq!(sent(&desk), [], "once is enough");
    }

    #[test]
    fn what_was_never_pressed_is_not_let_go() {
        let (mut sender, desk) = rig();
        desk.0.borrow_mut().locked = true;
        sender.carry_out(&[Action::Down(PcKey::MouseRight)]);
        assert!(sender.held().is_empty(), "Windows did not take it");
        sender.carry_out(&[Action::Down(PcKey::MouseLeft), Action::Up(PcKey::MouseLeft)]);
        desk.0.borrow_mut().locked = false;
        sender.carry_out(&[Action::Up(PcKey::MouseRight)]);
        assert_eq!(sent(&desk), [], "a lone release can open a menu");
    }

    #[test]
    fn a_window_that_swallows_strokes_leaves_nothing_down() {
        let (mut sender, desk) = rig();
        sender.carry_out(&[Action::Down(PcKey::MouseLeft), Action::Down(PcKey::Alt)]);
        sender.out_of_reach(true);
        // Windows says these arrived, and drops them.
        sender.carry_out(&[Action::Up(PcKey::MouseLeft), Action::Down(PcKey::Enter), Action::ReleaseAll]);
        sent(&desk);
        sender.out_of_reach(false);
        sender.make_up();
        let ups = [PcKey::MouseLeft, PcKey::Alt].map(|key| Stroke::Key(key, false));
        assert_eq!(sent(&desk).into_iter().collect::<Vec<_>>(), ups);
    }

    #[test]
    fn swapped_mouse_buttons_stay_swapped() {
        let click = Stroke::Key(PcKey::MouseLeft, true);
        assert_eq!(as_set_up(click, false), click);
        assert_eq!(as_set_up(click, true), Stroke::Key(PcKey::MouseRight, true));
        assert_eq!(as_set_up(Stroke::Key(PcKey::Enter, true), true), Stroke::Key(PcKey::Enter, true));
    }

    #[test]
    fn letting_go_of_what_is_not_held_sends_nothing() {
        let (mut sender, desk) = rig();
        sender.carry_out(&[Action::Up(PcKey::MouseRight), Action::ReleaseAll]);
        assert_eq!(desk.0.borrow().batches, 0);
    }

    #[test]
    fn broken_numbers_are_ignored() {
        let (mut sender, desk) = rig();
        sender.carry_out(&[
            Action::MoveBy(Vec2::new(f32::NAN, 0.0)),
            Action::Scroll(Vec2::new(0.0, f32::INFINITY)),
        ]);
        assert_eq!(desk.0.borrow().batches, 0);
    }

    #[test]
    fn every_pixel_survives_the_way_windows_counts() {
        for (start, length) in [(0, 1366), (0, 1920), (-1920, 4480), (0, 3840), (-2560, 7680), (0, 1)] {
            for pixel in start..start + length {
                let share = i64::from(share_of(pixel, start, length));
                let back = (share * i64::from(length) / 65_536) as i32 + start;
                assert_eq!(back, pixel, "in {length} from {start}");
            }
        }
    }
}
