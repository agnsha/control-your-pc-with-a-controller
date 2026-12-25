use super::*;
use crate::layout::Does;
use model::{TargetKind, TextEdit};
use motion::Motion;
use pretend::PadScript;
use std::collections::BTreeSet;

const SCREEN: Area = Area::new(0.0, 0.0, 1920.0, 1080.0);
const SONY: PadAbilities = PadAbilities {
    gyro: true,
    accelerometer: true,
    touchpad: true,
    light: true,
    rumble: true,
    trigger_rumble: false,
};

/// A pretend PC that does what the brain asks and writes it down.
struct Pc {
    brain: Brain,
    script: PadScript,
    motion: Motion,
    pointer: Vec2,
    targets: Vec<Target>,
    held: BTreeSet<PcKey>,
    /// Keys as they went down, with everything held at that moment.
    log: Vec<String>,
    text: String,
    wheel: Vec2,
    /// How far the window in front was moved, and how much it grew.
    window: (Vec2, Vec2),
    lights: Vec<Feel>,
    asks: Vec<Request>,
}

/// With every extra switched on.
fn everything() -> Preferences {
    Preferences { swipes: true, wheel: true, gestures: true, ..Preferences::default() }
}

/// With what is new in version 1 as well.
fn with_ideas() -> Preferences {
    Preferences { hop: true, glide: true, find: true, ..everything() }
}

impl Pc {
    fn with(pad: PadAbilities) -> Self {
        let brain = Brain::new(everything());
        let mut pc = Self {
            brain,
            script: PadScript::new(),
            motion: Motion::new(),
            pointer: Vec2::new(500.0, 500.0),
            targets: Vec::new(),
            held: BTreeSet::new(),
            log: Vec::new(),
            text: String::new(),
            wheel: Vec2::ZERO,
            window: (Vec2::ZERO, Vec2::ZERO),
            lights: Vec::new(),
            asks: Vec::new(),
        };
        pc.tell(News::PadBack(pad));
        pc.play(|s| s.wait_ms(20));
        pc
    }

    /// The top button opens the app's own keyboard, as somebody can choose.
    fn that_types(pad: PadAbilities) -> Self {
        let mut pc = Self::with(pad);
        let mut wishes = everything();
        wishes.layout.set(Button::Top, Does::Keyboard);
        pc.brain.set_preferences(wishes);
        pc
    }

    fn tell(&mut self, news: News) -> &mut Self {
        let decision = self.brain.happened(news);
        self.apply(decision);
        self
    }

    fn play(&mut self, write: impl FnOnce(&mut PadScript) -> &mut PadScript) -> &mut Self {
        write(&mut self.script);
        for record in self.script.take() {
            let tilted = record.motion.map_or(Vec2::ZERO, |m| self.motion.step(&m, record.time_us));
            let desk = Desk { pointer: self.pointer, screen: SCREEN, targets: &self.targets, program: 1 };
            let decision = self.brain.step(&record, tilted, &desk);
            self.apply(decision);
        }
        self
    }

    fn apply(&mut self, decision: Decision) {
        for action in decision.actions {
            match action {
                Action::Down(key) => {
                    assert!(self.held.insert(key), "{key:?} pressed twice");
                    if ![PcKey::Ctrl, PcKey::Shift, PcKey::Alt, PcKey::Windows].contains(&key) {
                        let names: Vec<String> = self.held.iter().map(|k| format!("{k:?}")).collect();
                        self.log.push(names.join("+"));
                    }
                }
                Action::Up(key) => assert!(self.held.remove(&key), "{key:?} let go but not held"),
                Action::ReleaseAll => self.held.clear(),
                Action::MoveBy(by) => self.pointer += by,
                Action::MoveTo(at) => self.pointer = at,
                Action::Open(which) => self.log.push(format!("open {which}")),
                Action::NextScreen => self.log.push("next screen".to_owned()),
                Action::Scroll(by) => self.wheel += by,
                Action::Window { by, grow } => {
                    self.window.0 += by;
                    self.window.1 += grow;
                }
                Action::Menu(step) => self.log.push(format!("{step:?}")),
                Action::CloseWindow => self.log.push("close window".to_owned()),
                Action::Feel(feel) => self.lights.push(feel),
                Action::Edit(TextEdit::Type(text)) => self.text.push_str(&text),
                Action::Edit(TextEdit::Erase(count)) => (0..count).for_each(|_| {
                    self.text.pop();
                }),
                Action::Edit(TextEdit::Enter) => self.text.push('\n'),
            }
        }
        self.asks.extend(decision.ask);
    }

    fn pressed(&mut self, write: impl FnOnce(&mut PadScript) -> &mut PadScript) -> Vec<String> {
        self.log.clear();
        self.play(write);
        std::mem::take(&mut self.log)
    }
}

#[test]
fn each_button_does_what_the_plan_says_while_moving() {
    let mut pc = Pc::with(SONY);
    for (button, wanted) in [
        (Button::Bottom, "MouseLeft"),
        (Button::Left, "MouseRight"),
        (Button::LeftStick, "MouseMiddle"),
        (Button::Right, "Escape"),
        (Button::R1, "Enter"),
        (Button::Up, "Up"),
        (Button::Down, "Down"),
        (Button::DpadLeft, "Left"),
        (Button::DpadRight, "Right"),
        (Button::Touchpad, "MouseLeft"),
        (Button::Share, "Windows+PrintScreen"),
    ] {
        assert_eq!(pc.pressed(|s| s.tap(button)), [wanted], "{button:?}");
        assert!(pc.held.is_empty(), "{button:?} left {:?} down", pc.held);
    }
    assert_eq!(pc.pressed(|s| s.tap(Button::Home)), ["Open"]);
}

#[test]
fn options_presses_the_windows_key_alone_when_let_go() {
    let mut pc = Pc::with(SONY);
    let record = |buttons| PadRecord { buttons, ..PadRecord::at_rest(model::PadId(1), 90_000_000) };
    let desk = Desk { pointer: Vec2::ZERO, screen: SCREEN, targets: &[], program: 0 };
    let down = pc.brain.step(&record(ButtonSet::EMPTY.with(Button::Options)), Vec2::ZERO, &desk);
    assert_eq!(down.actions, []);
    let up = pc.brain.step(&record(ButtonSet::EMPTY), Vec2::ZERO, &desk);
    assert_eq!(up.actions, [Action::Down(PcKey::Windows), Action::Up(PcKey::Windows)]);
}

#[test]
fn holding_the_right_button_goes_back_once_instead_of_esc() {
    let mut pc = Pc::with(SONY);
    let keys = pc.pressed(|s| s.down(Button::Right).wait_ms(1_500).up(Button::Right));
    assert_eq!(keys, ["Back"]);
}

#[test]
fn pulling_the_trigger_and_moving_drags_without_jumping() {
    let mut pc = Pc::with(SONY);
    let far = Area::new(900.0, 480.0, 960.0, 520.0);
    pc.targets = vec![Target::new(far, TargetKind::Click)];
    pc.play(|s| s.pull_right());
    assert_eq!(pc.held.iter().collect::<Vec<_>>(), [&PcKey::MouseLeft]);
    pc.play(|s| s.sticks(Vec2::ZERO, Vec2::new(1.0, 0.0)).wait_ms(40).sticks(Vec2::ZERO, Vec2::ZERO));
    assert!((510.0..800.0).contains(&pc.pointer.x), "{:?}", pc.pointer);
    pc.play(|s| s.release_right());
    assert!(pc.held.is_empty());
}

#[test]
fn a_flick_lands_on_a_button_and_a_click_then_hits_it() {
    let mut pc = Pc::with(SONY);
    let target = Area::new(880.0, 485.0, 960.0, 515.0);
    pc.targets = vec![Target::new(target, TargetKind::Click)];
    // Clicked while the pointer is still gliding.
    pc.play(|s| {
        s.sticks(Vec2::ZERO, Vec2::new(1.0, 0.0)).sticks(Vec2::ZERO, Vec2::ZERO).down(Button::Bottom)
    });
    assert!(target.contains(pc.pointer), "{:?}", pc.pointer);
    assert_eq!(pc.log.last().map(String::as_str), Some("MouseLeft"));
}

#[test]
fn tilting_moves_the_pointer_only_while_the_left_trigger_is_held() {
    let mut pc = Pc::with(SONY);
    pc.play(|s| s.aim_by(Vec2::new(10.0, 0.0), 200));
    assert_eq!(pc.pointer, Vec2::new(500.0, 500.0));
    pc.play(|s| s.pull_left().aim_by(Vec2::new(10.0, 0.0), 200).wait_ms(50));
    // Ten degrees of thirty is a third of the screen.
    assert!((pc.pointer.x - 1_140.0).abs() < 15.0, "{:?}", pc.pointer);
}

#[test]
fn without_a_gyro_the_left_trigger_slows_the_stick() {
    let run = |slow: bool| {
        let mut pc = Pc::with(PadAbilities::default());
        if slow {
            pc.play(|s| s.pull_left());
        }
        pc.play(|s| s.sticks(Vec2::ZERO, Vec2::new(1.0, 0.0)).wait_ms(200));
        pc.pointer.x - 500.0
    };
    let share = run(true) / run(false);
    assert!((share - tune::SLOWED).abs() < 0.01, "{share}");
}

#[test]
fn the_left_stick_scrolls_and_a_held_arrow_repeats() {
    let mut pc = Pc::with(SONY);
    pc.play(|s| s.sticks(Vec2::new(0.0, 1.0), Vec2::ZERO).wait_ms(970).sticks(Vec2::ZERO, Vec2::ZERO));
    assert!((pc.wheel.y - tune::SCROLL_SPEED).abs() < 1.0, "{:?}", pc.wheel);
    assert_eq!(pc.wheel.x, 0.0);
    let keys = pc.pressed(|s| s.down(Button::Down).wait_ms(800).up(Button::Down));
    assert!((8..=11).contains(&keys.len()), "{}", keys.len());
}

#[test]
fn the_touchpad_works_like_a_laptops() {
    let mut pc = Pc::with(SONY);
    pc.play(|s| s.finger(Some(Vec2::new(0.2, 0.5))).finger(Some(Vec2::new(0.45, 0.5))).finger(None));
    assert!((pc.pointer.x - 884.0).abs() < 1.0, "{:?}", pc.pointer);
    // Putting the finger down somewhere else must not jump.
    pc.play(|s| s.finger(Some(Vec2::new(0.9, 0.1))).finger(None));
    assert!((pc.pointer.x - 884.0).abs() < 1.0, "{:?}", pc.pointer);
}

#[test]
fn two_ways_of_holding_the_left_button_are_one_click() {
    let mut pc = Pc::with(SONY);
    pc.play(|s| s.pull_right().down(Button::Touchpad).release_right());
    assert!(pc.held.contains(&PcKey::MouseLeft), "the touchpad still holds it");
    pc.play(|s| s.up(Button::Touchpad));
    assert!(pc.held.is_empty());
    assert_eq!(pc.log.len(), 1);
}

#[test]
fn quick_actions_last_while_l1_is_held() {
    let mut pc = Pc::with(SONY);
    pc.play(|s| s.down(Button::L1));
    assert_eq!(pc.brain.mode(), Mode::Quick);
    for (button, wanted) in [
        (Button::Bottom, "PlayPause"),
        (Button::Left, "Mute"),
        (Button::Top, "Tab+Windows"),
        (Button::Right, "Ctrl+W"),
        (Button::DpadLeft, "Windows+Left"),
        (Button::R1, "Enter"),
    ] {
        let mut keys = pc.pressed(|s| s.tap(button));
        keys.iter_mut().for_each(|k| {
            let mut parts: Vec<&str> = k.split('+').collect();
            parts.sort_unstable();
            *k = parts.join("+");
        });
        let mut wanted: Vec<&str> = wanted.split('+').collect();
        wanted.sort_unstable();
        assert_eq!(keys, [wanted.join("+")], "{button:?}");
    }
    assert_eq!(pc.pressed(|s| s.pull_right().release_right()).len(), 1, "next tab");
    assert_eq!(pc.pressed(|s| s.pull_left().release_left()).len(), 1, "previous tab");
    let volume = pc.pressed(|s| s.down(Button::Up).wait_ms(500).up(Button::Up));
    assert!(volume.len() >= 3 && volume.iter().all(|k| k == "VolumeUp"), "{volume:?}");
    pc.play(|s| s.sticks(Vec2::ZERO, Vec2::ZERO).up(Button::L1));
    assert_eq!(pc.brain.mode(), Mode::Moving);
    assert!(pc.held.is_empty());
}

#[test]
fn switching_windows_keeps_alt_down_until_l1_is_let_go() {
    let mut pc = Pc::with(SONY);
    let push = Vec2::new(1.0, 0.0);
    pc.play(|s| {
        s.down(Button::L1).sticks(push, Vec2::ZERO).sticks(Vec2::ZERO, Vec2::ZERO).sticks(push, Vec2::ZERO)
    });
    assert_eq!(pc.log, ["Tab+Alt", "Tab+Alt"]);
    assert!(pc.held.contains(&PcKey::Alt));
    pc.play(|s| s.up(Button::L1));
    assert!(pc.held.is_empty());
}

#[test]
fn sliding_on_the_touchpad_turns_the_volume_in_quick_actions() {
    let mut pc = Pc::with(SONY);
    pc.play(|s| s.down(Button::L1));
    let keys =
        pc.pressed(|s| s.finger(Some(Vec2::new(0.3, 0.5))).finger(Some(Vec2::new(0.5, 0.5))).finger(None));
    assert_eq!(keys, ["VolumeUp"; 3]);
}

#[test]
fn the_keyboard_opens_types_and_closes() {
    let mut pc = Pc::that_types(SONY);
    assert_eq!(pc.brain.keyboard(), None);
    pc.play(|s| s.down(Button::Top));
    assert_eq!(pc.brain.mode(), Mode::Typing);
    assert_eq!(pc.text, "", "opening it is not a space");
    pc.play(|s| s.up(Button::Top).tap(Button::Bottom).tap(Button::Top).tap(Button::Options));
    assert_eq!(pc.text.len(), 3, "{:?}", pc.text);
    assert!(pc.text.ends_with(" \n"));
    assert!(pc.brain.keyboard().is_some());
    pc.play(|s| s.tap(Button::Right));
    assert_eq!(pc.brain.mode(), Mode::Moving);
    assert_eq!(pc.log.iter().filter(|k| *k == "Escape").count(), 0, "closing it is not Esc");
}

#[test]
fn typing_follows_whatever_the_hands_use() {
    let mut pc = Pc::that_types(SONY);
    pc.play(|s| s.tap(Button::Top));
    let lit = |pc: &Pc| pc.brain.keyboard().unwrap().lit.len();
    assert_eq!(lit(&pc), 1, "a gyro pad starts with one pointer");
    pc.play(|s| s.sticks(Vec2::new(-1.0, 0.0), Vec2::ZERO));
    assert_eq!(lit(&pc), 2, "two thumbs");
    pc.play(|s| s.pull_left().release_left());
    assert_eq!(pc.text, "a");
    pc.play(|s| s.sticks(Vec2::ZERO, Vec2::ZERO).aim_by(Vec2::new(1.0, 0.0), 50));
    assert_eq!(lit(&pc), 2, "a small tremble does not switch");
    pc.play(|s| s.aim_by(Vec2::new(8.0, 0.0), 200));
    assert_eq!(lit(&pc), 1, "a real tilt does");
}

#[test]
fn a_pad_without_a_gyro_types_with_two_sticks() {
    let mut pc = Pc::that_types(PadAbilities::default());
    pc.play(|s| s.tap(Button::Top).pull_right().release_right());
    assert_eq!(pc.text, "k");
}

#[test]
fn typing_has_its_own_extras() {
    let mut pc = Pc::that_types(SONY);
    pc.play(|s| s.tap(Button::Top));
    assert_eq!(pc.pressed(|s| s.tap(Button::LeftStick)), ["Windows+Period"]);
    assert_eq!(pc.pressed(|s| s.tap(Button::Share)), ["Windows+H"]);
    assert_eq!(pc.pressed(|s| s.down(Button::L1).tap(Button::DpadLeft).up(Button::L1)), ["Left"]);
}

#[test]
fn after_moving_the_cursor_no_guess_replaces_what_stood_there() {
    let mut pc = Pc::that_types(SONY);
    let offer = |pc: &mut Pc| {
        let id = pc.asks.last().unwrap().id;
        let decision = pc.brain.answer(Guess { id, words: vec!["hello".into()], next: None });
        pc.apply(decision);
    };
    pc.play(|s| s.tap(Button::Top).tap(Button::Bottom));
    offer(&mut pc);
    let typed = pc.text.clone();
    pc.play(|s| {
        s.down(Button::L1).tap(Button::DpadLeft).up(Button::L1).tap(Button::Up).tap(Button::DpadLeft)
    });
    assert_eq!(pc.text, typed);
}

#[test]
fn another_window_in_front_drops_the_half_made_word() {
    let mut pc = Pc::that_types(SONY);
    pc.play(|s| s.tap(Button::Top).pull_right().aim_by(Vec2::new(12.0, 0.0), 300));
    pc.asks.clear();
    pc.tell(News::OtherWindow);
    pc.play(|s| s.release_right().wait_ms(50));
    assert!(pc.asks.iter().all(|a| !matches!(a.made, words::Made::Swipe { .. })), "{:?}", pc.asks);
    assert_eq!(pc.text, "");
}

#[test]
fn share_and_options_held_for_a_second_switch_everything_off_and_on() {
    let mut pc = Pc::that_types(SONY);
    let hold = |pc: &mut Pc, ms: u64| {
        pc.play(|s| {
            s.down(Button::Share).down(Button::Options).wait_ms(ms).up(Button::Options).up(Button::Share)
        });
    };
    hold(&mut pc, 500);
    assert_eq!(pc.brain.mode(), Mode::Moving, "too short");
    assert!(pc.log.is_empty(), "and no screenshot or Start menu either: {:?}", pc.log);
    pc.play(|s| s.pull_right());
    hold(&mut pc, 2_500);
    assert_eq!(pc.brain.mode(), Mode::Off(OffReason::Person), "once, not on and off again");
    assert!(pc.held.is_empty(), "the drag is over");
    pc.log.clear();
    let from = pc.pointer;
    pc.play(|s| {
        s.release_right().tap(Button::Bottom).tap(Button::Top).sticks(Vec2::ZERO, Vec2::new(1.0, 0.0))
    });
    assert!(pc.log.is_empty() && pc.pointer == from, "off means nothing is sent");
    pc.play(|s| s.sticks(Vec2::ZERO, Vec2::ZERO));
    hold(&mut pc, 1_100);
    assert_eq!(pc.brain.mode(), Mode::Moving);
}

#[test]
fn it_stays_off_until_every_reason_is_gone() {
    let mut pc = Pc::that_types(SONY);
    pc.tell(News::Game(true));
    assert_eq!(pc.brain.mode(), Mode::Off(OffReason::Game));
    pc.tell(News::PadLost);
    assert_eq!(pc.brain.mode(), Mode::Off(OffReason::PadLost));
    pc.tell(News::PadBack(SONY));
    assert_eq!(pc.brain.mode(), Mode::Off(OffReason::Game));
    pc.tell(News::Game(false));
    assert_eq!(pc.brain.mode(), Mode::Moving);
    pc.tell(News::Locked(true)).tell(News::OffOrOn).tell(News::Locked(false));
    assert_eq!(pc.brain.mode(), Mode::Off(OffReason::Person));
    pc.tell(News::OffOrOn);
    assert_eq!(pc.brain.mode(), Mode::Moving);
}

#[test]
fn the_person_can_switch_it_on_in_a_game() {
    let mut pc = Pc::that_types(SONY);
    pc.tell(News::Game(true));
    let hold = |s: &mut PadScript| {
        s.down(Button::Share).down(Button::Options).wait_ms(1_100).up(Button::Options).up(Button::Share);
    };
    pc.play(|s| {
        hold(s);
        s
    });
    assert_eq!(pc.brain.mode(), Mode::Moving);
    pc.play(|s| {
        hold(s);
        s
    });
    assert_eq!(pc.brain.mode(), Mode::Off(OffReason::Person));
}

#[test]
fn speeds_can_be_set() {
    let run = |speed: f32| {
        let mut pc = Pc::that_types(PadAbilities::default());
        pc.brain.set_preferences(Preferences { pointer_speed: speed, scroll_speed: speed, ..everything() });
        pc.play(|s| s.sticks(Vec2::new(0.0, 1.0), Vec2::new(1.0, 0.0)).wait_ms(200));
        (pc.pointer.x - 500.0, pc.wheel.y)
    };
    let (slow, fast) = (run(1.0), run(1.5));
    assert!(
        (fast.0 / slow.0 - 1.5).abs() < 0.01 && (fast.1 / slow.1 - 1.5).abs() < 0.01,
        "{slow:?} {fast:?}"
    );
}

#[test]
fn buttons_held_when_the_pad_comes_back_are_not_new_presses() {
    let mut pc = Pc::that_types(SONY);
    pc.play(|s| s.down(Button::Bottom));
    pc.tell(News::PadLost);
    assert!(pc.held.is_empty());
    pc.log.clear();
    pc.tell(News::PadBack(SONY));
    pc.play(|s| s.wait_ms(50).up(Button::Bottom));
    assert!(pc.log.is_empty() && pc.held.is_empty());
    assert_eq!(pc.pressed(|s| s.tap(Button::Bottom)), ["MouseLeft"]);
}

#[test]
fn another_controller_taking_over_lets_go_of_everything() {
    let mut pc = Pc::that_types(SONY);
    pc.play(|s| s.pull_right());
    pc.tell(News::PadBack(PadAbilities::default()));
    assert!(pc.held.is_empty());
}

#[test]
fn the_light_shows_the_mode() {
    let mut pc = Pc::that_types(SONY);
    pc.lights.clear();
    pc.play(|s| s.tap(Button::Top).tap(Button::Right).down(Button::L1).up(Button::L1));
    let lights: Vec<&Feel> = pc.lights.iter().filter(|f| matches!(f, Feel::Light(..))).collect();
    let (blue, green, amber) = (Feel::Light(0, 60, 160), Feel::Light(0, 130, 40), Feel::Light(170, 90, 0));
    assert_eq!(lights, [&green, &blue, &amber, &blue]);
}

#[test]
fn a_gap_in_the_signal_never_makes_the_pointer_jump() {
    let mut pc = Pc::that_types(SONY);
    let desk = Desk { pointer: Vec2::ZERO, screen: SCREEN, targets: &[], program: 0 };
    let push = |time_us| PadRecord {
        right_stick: Vec2::new(1.0, 0.0),
        ..PadRecord::at_rest(model::PadId(1), time_us)
    };
    pc.brain.step(&push(90_000_000), Vec2::ZERO, &desk);
    let after = pc.brain.step(&push(90_400_000), Vec2::ZERO, &desk);
    assert!(!after.actions.iter().any(|a| matches!(a, Action::MoveBy(_))), "{after:?}");
}

#[test]
fn letting_go_of_a_button_in_another_mode_does_nothing() {
    let mut pc = Pc::that_types(SONY);
    // Options goes down while typing and comes up after the keyboard closed.
    pc.play(|s| s.tap(Button::Top).down(Button::Options).tap(Button::Right));
    assert_eq!(pc.pressed(|s| s.up(Button::Options)), Vec::<String>::new());
    pc.play(|s| s.down(Button::Share).tap(Button::L1));
    assert_eq!(pc.pressed(|s| s.up(Button::Share)), Vec::<String>::new());
}

#[test]
fn a_stick_still_pushed_after_quick_actions_waits_for_a_rest() {
    let mut pc = Pc::with(SONY);
    pc.brain.set_preferences(Preferences { swipes: false, ..everything() });
    let up = Vec2::new(0.0, -1.0);
    pc.play(|s| s.down(Button::L1).sticks(Vec2::new(1.0, 0.3), up).wait_ms(100));
    let (pointer, wheel) = (pc.pointer, pc.wheel);
    pc.play(|s| s.up(Button::L1).wait_ms(300));
    assert_eq!((pc.pointer, pc.wheel), (pointer, wheel), "volume must not turn into a pointer that runs off");
    pc.play(|s| s.sticks(Vec2::ZERO, Vec2::ZERO).sticks(up, up).wait_ms(100));
    assert!(pc.pointer != pointer && pc.wheel != wheel, "after a rest both work again");
}

#[test]
fn a_stick_pushed_before_quick_actions_waits_too() {
    let mut pc = Pc::with(SONY);
    pc.brain.set_preferences(Preferences { swipes: false, ..everything() });
    let keys = pc
        .pressed(|s| s.sticks(Vec2::ZERO, Vec2::new(0.0, -1.0)).down(Button::L1).wait_ms(500).up(Button::L1));
    assert_eq!(keys, Vec::<String>::new(), "moving the pointer up is not turning the volume up");
}

#[test]
fn an_arrow_still_held_after_quick_actions_waits_for_a_new_press() {
    let mut pc = Pc::that_types(SONY);
    pc.play(|s| s.down(Button::L1).down(Button::DpadLeft));
    let keys = pc.pressed(|s| s.up(Button::L1).wait_ms(900).up(Button::DpadLeft));
    assert_eq!(keys, Vec::<String>::new());
    assert_eq!(pc.pressed(|s| s.tap(Button::DpadLeft)), ["Left"]);
}

#[test]
fn the_second_finger_goes_on_when_the_first_is_lifted() {
    let mut pc = Pc::that_types(SONY);
    let (a, b) = (Vec2::new(0.2, 0.5), Vec2::new(0.7, 0.5));
    pc.play(|s| s.fingers(Some(a), Some(b)).fingers(None, Some(b)));
    let from = pc.pointer.x;
    pc.play(|s| s.fingers(None, Some(b + Vec2::new(0.1, 0.0))));
    assert!((pc.pointer.x - from - 153.6).abs() < 1.0, "{} from {from}", pc.pointer.x);
}

#[test]
fn lifting_one_of_two_fingers_does_not_turn_the_volume() {
    let mut pc = Pc::that_types(SONY);
    pc.play(|s| s.down(Button::L1));
    pc.log.clear();
    let other = Some(Vec2::new(0.9, 0.5));
    pc.play(|s| s.fingers(Some(Vec2::new(0.1, 0.5)), other).fingers(None, other));
    assert!(pc.log.is_empty(), "{:?}", pc.log);
}

#[test]
fn a_pad_that_comes_back_with_both_buttons_held_is_not_switched_off() {
    let mut pc = Pc::that_types(SONY);
    pc.play(|s| s.down(Button::Share).down(Button::Options));
    pc.tell(News::PadLost).tell(News::PadBack(SONY));
    pc.play(|s| s.wait_ms(1_500));
    assert_eq!(pc.brain.mode(), Mode::Moving);
}

#[test]
fn one_button_starts_and_stops_windows_voice_typing() {
    let mut pc = Pc::with(SONY);
    assert_eq!(pc.pressed(|s| s.tap(Button::Top)), ["Windows+H"]);
    assert_eq!(pc.brain.mode(), Mode::Writing { listening: true });
    let pointer = pc.pointer;
    let keys = pc.pressed(|s| s.tap(Button::Left).tap(Button::R1).tap(Button::Bottom).tap(Button::DpadLeft));
    assert_eq!(keys, ["Backspace", "Enter", "MouseLeft", "Left"], "the text can be put right on the way");
    pc.play(|s| s.sticks(Vec2::ZERO, Vec2::new(1.0, 0.0)).wait_ms(400).sticks(Vec2::ZERO, Vec2::ZERO));
    assert!(pc.pointer.x > pointer.x, "the pointer still moves");
    assert_eq!(pc.pressed(|s| s.tap(Button::Top)), ["Windows+H"]);
    assert_eq!(pc.brain.mode(), Mode::Writing { listening: false });
    assert_eq!(
        pc.pressed(|s| s.down(Button::Left).wait_ms(700).up(Button::Left)).len(),
        8,
        "erasing repeats"
    );
    pc.play(|s| s.wait_ms(11_000));
    assert_eq!(pc.brain.mode(), Mode::Moving, "it closes by itself");
    assert_eq!(pc.pressed(|s| s.tap(Button::Left)), ["MouseRight"]);
}

#[test]
fn leaving_never_leaves_windows_listening() {
    let quit: [fn(&mut Pc); 4] = [
        |pc| _ = pc.play(|s| s.tap(Button::Right)),
        |pc| _ = pc.play(|s| s.down(Button::L1)),
        |pc| _ = pc.tell(News::OffOrOn),
        |pc| _ = pc.tell(News::PadLost),
    ];
    for quit in quit {
        let mut pc = Pc::with(SONY);
        pc.play(|s| s.tap(Button::Top).wait_ms(30_000));
        assert_eq!(pc.brain.mode(), Mode::Writing { listening: true }, "a long pause is no reason");
        pc.log.clear();
        quit(&mut pc);
        assert_eq!(pc.log, ["Windows+H"]);
        assert_ne!(pc.brain.mode(), Mode::Writing { listening: true });
        assert!(pc.held.is_empty());
    }
    // It may also have stopped by itself.
    let mut pc = Pc::with(SONY);
    pc.play(|s| s.tap(Button::Top)).tell(News::Listening(false));
    assert_eq!(pc.pressed(|s| s.tap(Button::Right)), Vec::<String>::new(), "that is not Esc either");
}

fn flick(pc: &mut Pc, y: f32) {
    pc.play(|s| s.sticks(Vec2::ZERO, Vec2::new(0.0, y)).sticks(Vec2::ZERO, Vec2::ZERO).wait_ms(30));
}

#[test]
fn very_fast_flicks_open_the_windows_and_the_taskbar() {
    for (y, opened, row) in [(-1.0, "Tab+Windows", Row::Windows), (1.0, "Windows+T", Row::Taskbar)] {
        let mut pc = Pc::with(SONY);
        pc.log.clear();
        flick(&mut pc, y);
        assert_eq!(pc.log, [opened]);
        assert_eq!(pc.brain.mode(), Mode::Picking(row));
        // It brings its own window to the front.
        pc.tell(News::OtherWindow);
        let at = pc.pointer;
        let right = Vec2::new(1.0, 0.0);
        let keys = pc.pressed(|s| {
            s.sticks(Vec2::ZERO, right)
                .sticks(Vec2::ZERO, Vec2::ZERO)
                .tap(Button::DpadLeft)
                .tap(Button::Bottom)
        });
        assert_eq!(keys, ["Right", "Left", "Enter"]);
        assert_eq!(pc.pointer, at, "the pointer stays");
        assert_eq!(pc.brain.mode(), Mode::Moving);
    }
}

#[test]
fn a_row_closes_with_the_right_button_by_itself_or_after_a_real_click() {
    let mut pc = Pc::with(SONY);
    flick(&mut pc, 1.0);
    assert_eq!(pc.pressed(|s| s.tap(Button::Right)), ["Escape"]);
    assert_eq!(pc.brain.mode(), Mode::Moving);
    flick(&mut pc, 1.0);
    assert_eq!(pc.pressed(|s| s.wait_ms(9_000)), Vec::<String>::new());
    assert_eq!(pc.brain.mode(), Mode::Moving);
    flick(&mut pc, 1.0);
    pc.play(|s| s.wait_ms(1_500)).tell(News::OtherWindow);
    assert_eq!(pc.brain.mode(), Mode::Moving);
}

#[test]
fn very_fast_flicks_can_be_switched_off() {
    let mut pc = Pc::with(SONY);
    pc.brain.set_preferences(Preferences { swipes: false, ..everything() });
    pc.log.clear();
    flick(&mut pc, 1.0);
    assert_eq!((pc.log.len(), pc.brain.mode()), (0, Mode::Moving));
}

#[test]
fn every_button_can_do_everything_and_lets_go_again() {
    for button in Layout::BUTTONS {
        for does in Does::ALL {
            let mut pc = Pc::with(SONY);
            let mut wishes = everything();
            wishes.layout.set(button, does);
            pc.brain.set_preferences(wishes);
            let keys = pc.pressed(|s| s.tap(button).wait_ms(50));
            // Commands and reading send no keys; the app does the rest.
            let quiet = matches!(does, Does::Nothing | Does::Middle | Does::Keyboard | Does::Laser);
            let quiet =
                quiet || matches!(does, Does::Carry | Does::SlowPointer | Does::SayCommand | Does::ReadAloud);
            // The log leaves out the Windows key when it is alone.
            // Shortcuts that stand for nothing yet.
            let quiet = quiet || does == Does::StartMenu || does.name().starts_with("Shortcut");
            assert_eq!(keys.is_empty(), quiet, "{button:?} {does:?} {keys:?}");
            if does == Does::DragLock {
                pc.play(|s| s.tap(button).wait_ms(50));
            }
            assert!(pc.held.is_empty(), "{button:?} {does:?} left {:?} down", pc.held);
        }
    }
}

#[test]
fn letting_go_of_l1_does_what_the_wheel_points_at() {
    let turn = |slice: usize| {
        let angle = slice as f32 / WHEEL.len() as f32 * std::f32::consts::TAU;
        Vec2::new(angle.sin(), -angle.cos())
    };
    for (slice, does) in WHEEL.into_iter().enumerate() {
        let mut pc = Pc::with(SONY);
        pc.play(|s| s.down(Button::L1).sticks(Vec2::ZERO, turn(slice)));
        assert_eq!(pc.brain.slice(), Some(slice), "{does:?}");
        let keys = pc.pressed(|s| s.sticks(Vec2::ZERO, Vec2::ZERO).up(Button::L1));
        assert_eq!(keys.len(), 1, "{does:?} did {keys:?}");
        assert!(pc.held.is_empty());
        assert_eq!(pc.brain.slice(), None);
        assert_eq!(matches!(pc.brain.mode(), Mode::Picking(_)), does == Does::Windows);
    }
    let mut pc = Pc::with(SONY);
    let keys = pc.pressed(|s| {
        s.down(Button::L1).sticks(Vec2::ZERO, turn(3)).sticks(Vec2::ZERO, Vec2::ZERO).wait_ms(800);
        s.up(Button::L1)
    });
    assert_eq!(keys, Vec::<String>::new(), "going back to the middle and waiting changes nothing");
}

#[test]
fn the_wheel_and_the_gestures_can_be_switched_off() {
    let mut pc = Pc::with(SONY);
    pc.brain.set_preferences(Preferences { wheel: false, gestures: false, ..everything() });
    pc.play(|s| s.down(Button::L1).wait_ms(100));
    assert_eq!(pc.brain.mode(), Mode::Moving);
    let apart = [Vec2::new(0.4, 0.5), Vec2::new(0.6, 0.5)];
    fingers(&mut pc, apart, [Vec2::new(0.25, 0.5), Vec2::new(0.75, 0.5)], 300);
    assert!(pc.wheel.length() < 0.01 && pc.log.is_empty(), "{:?} {:?}", pc.wheel, pc.log);
}

#[test]
fn clicks_teach_it_where_the_person_goes() {
    let mut pc = Pc::with(SONY);
    pc.targets = vec![Target::new(Area::new(900.0, 480.0, 980.0, 520.0), TargetKind::Click)];
    assert!(pc.brain.habits().is_empty());
    pc.play(|s| s.sticks(Vec2::ZERO, Vec2::new(1.0, 0.0)).wait_ms(60).sticks(Vec2::ZERO, Vec2::ZERO));
    assert_eq!(pc.brain.aim(), Some(pc.targets[0].area), "it can be shown");
    pc.play(|s| s.wait_ms(200).tap(Button::Bottom));
    assert!(!pc.brain.habits().is_empty());
    pc.play(|s| s.wait_ms(2_000));
    assert_eq!(pc.brain.aim(), None);
}

#[test]
fn a_button_that_changes_while_it_is_held_still_lets_go() {
    let mut pc = Pc::with(SONY);
    pc.play(|s| s.down(Button::Left));
    assert_eq!(pc.held, BTreeSet::from([PcKey::MouseRight]));
    let mut wishes = everything();
    wishes.layout.set(Button::Left, Does::Copy);
    pc.brain.set_preferences(wishes);
    pc.play(|s| s.up(Button::Left));
    assert!(pc.held.is_empty());
}

/// Moves both fingers in a straight line, over `ms`.
fn fingers(pc: &mut Pc, from: [Vec2; 2], to: [Vec2; 2], ms: u64) {
    let steps = (ms / 4).max(1);
    let start = pc.brain.before.unwrap().time_us;
    for i in 0..=steps + 1 {
        let along = i.min(steps) as f32 / steps as f32;
        let touch = |k: usize| Some(model::Touch { at: from[k].lerp(to[k], along) });
        let touches = if i > steps { [None, None] } else { [touch(0), touch(1)] };
        let time_us = start + (i + 1) * 4_000;
        let record = PadRecord { touches, ..PadRecord::at_rest(model::PadId(1), time_us) };
        let desk = Desk { pointer: pc.pointer, screen: SCREEN, targets: &[], program: 0 };
        let decision = pc.brain.step(&record, Vec2::ZERO, &desk);
        pc.apply(decision);
    }
}

#[test]
fn two_fingers_scroll_zoom_and_go_back_and_forward() {
    let at = |x: f32, y: f32| Vec2::new(x, y);
    let apart = [at(0.4, 0.5), at(0.6, 0.5)];
    let mut pc = Pc::with(SONY);
    fingers(&mut pc, apart, [at(0.4, 0.2), at(0.6, 0.2)], 300);
    assert!(pc.wheel.y > 2.0, "pushing the page up shows what is below: {:?}", pc.wheel);

    let mut pc = Pc::with(SONY);
    fingers(&mut pc, apart, [at(0.25, 0.5), at(0.75, 0.5)], 300);
    assert_eq!(pc.wheel, Vec2::new(0.0, -5.0), "apart is larger");
    let mut pc = Pc::with(SONY);
    fingers(&mut pc, [at(0.2, 0.5), at(0.8, 0.5)], [at(0.35, 0.5), at(0.65, 0.5)], 300);
    assert!((4.0..=6.0).contains(&pc.wheel.y), "together is smaller: {:?}", pc.wheel);

    for (by, wanted) in [(0.35, "Back"), (-0.35, "Forward")] {
        let mut pc = Pc::with(SONY);
        fingers(&mut pc, apart, [at(0.4 + by, 0.5), at(0.6 + by, 0.5)], 150);
        assert_eq!(pc.log, [wanted]);
        assert_eq!(pc.wheel, Vec2::ZERO);
        // The same way but slowly is scrolling sideways.
        let mut pc = Pc::with(SONY);
        fingers(&mut pc, apart, [at(0.4 + by, 0.5), at(0.6 + by, 0.5)], 900);
        assert!(pc.log.is_empty() && pc.wheel.x != 0.0);
    }
}

#[test]
fn fingers_that_tremble_or_lean_do_not_make_another_gesture() {
    let at = |x: f32, y: f32| Vec2::new(x, y);
    // Resting: a little closer together, and nothing happens.
    let mut pc = Pc::with(SONY);
    fingers(&mut pc, [at(0.4, 0.5), at(0.6, 0.5)], [at(0.412, 0.5), at(0.588, 0.5)], 300);
    assert!(pc.log.is_empty() && pc.wheel == Vec2::ZERO, "{:?} {:?}", pc.log, pc.wheel);
    // Scrolling while the fingers also drift apart stays scrolling.
    let mut straight = Pc::with(SONY);
    fingers(&mut straight, [at(0.4, 0.9), at(0.6, 0.9)], [at(0.4, 0.3), at(0.6, 0.3)], 400);
    let mut leaning = Pc::with(SONY);
    fingers(&mut leaning, [at(0.4, 0.9), at(0.6, 0.9)], [at(0.35, 0.3), at(0.65, 0.3)], 400);
    assert!(leaning.wheel.y > 0.0 && (leaning.wheel.y / straight.wheel.y - 1.0).abs() < 0.1);
    // One above the other: the pad is half as high as it is wide.
    let mut pc = Pc::with(SONY);
    fingers(&mut pc, [at(0.5, 0.4), at(0.5, 0.6)], [at(0.5, 0.1), at(0.5, 0.9)], 300);
    assert!((-6.0..=-5.0).contains(&pc.wheel.y), "{:?}", pc.wheel);
    // A quick stroke that is as much down as sideways is no swipe.
    let mut pc = Pc::with(SONY);
    fingers(&mut pc, [at(0.3, 0.1), at(0.5, 0.1)], [at(0.6, 0.7), at(0.8, 0.7)], 150);
    assert!(pc.log.is_empty() && pc.wheel.y != 0.0, "{:?}", pc.log);
}

#[test]
fn the_layout_for_videos_leaves_the_trigger_and_other_buttons_alone() {
    let mut pc = Pc::with(SONY);
    let layout = Layout::default().for_video();
    pc.brain.set_preferences(Preferences { layout, ..everything() });
    let keys = pc.pressed(|s| {
        s.tap(Button::Bottom).tap(Button::Left).tap(Button::DpadRight).tap(Button::Right);
        s.pull_right().release_right()
    });
    assert_eq!(keys, ["PlayPause", "F", "Right", "Escape", "MouseLeft"]);
}

#[test]
fn options_as_a_mouse_button_clicks_when_let_go_and_not_with_share() {
    let mut pc = Pc::with(SONY);
    let mut layout = Layout::default();
    layout.set(Button::Options, crate::Does::Click);
    pc.brain.set_preferences(Preferences { layout, ..everything() });
    pc.play(|s| s.down(Button::Options));
    assert!(pc.held.is_empty(), "it can still become the pair that switches off");
    assert_eq!(pc.pressed(|s| s.up(Button::Options)), ["MouseLeft"]);
    assert!(pc.held.is_empty());
    let keys =
        pc.pressed(|s| s.down(Button::Share).down(Button::Options).up(Button::Share).up(Button::Options));
    assert!(keys.is_empty(), "{keys:?}");
}

#[test]
fn pressing_the_right_stick_fetches_the_pointer_and_nothing_else_moves_it() {
    let mut pc = Pc::with(SONY);
    pc.pointer = Vec2::new(12.0, 900.0);
    pc.play(|s| s.tap(Button::Bottom).tap(Button::Right).tap(Button::Options).tap(Button::Top));
    assert_eq!(pc.pointer, Vec2::new(12.0, 900.0));
    let mut pc = Pc::with(SONY);
    pc.pointer = Vec2::new(12.0, 900.0);
    pc.play(|s| s.tap(Button::RightStick));
    assert_eq!(pc.pointer, SCREEN.middle());
}

#[test]
fn sliding_along_the_touchpad_turns_the_volume_as_far_as_the_finger_goes() {
    let mut pc = Pc::with(SONY);
    pc.play(|s| s.down(Button::L1));
    for (from, to, wanted) in [(0.2, 0.7, "VolumeUp"), (0.7, 0.2, "VolumeDown")] {
        pc.log.clear();
        pc.play(|s| {
            for i in 0..=60 {
                s.fingers(Some(Vec2::new(from + (to - from) * i as f32 / 60.0, 0.5)), None);
            }
            s.fingers(None, None)
        });
        assert!((7..=9).contains(&pc.log.len()), "{:?}", pc.log);
        assert!(pc.log.iter().all(|key| key == wanted), "{:?}", pc.log);
    }
}

#[test]
fn at_first_only_pointing_clicking_scrolling_and_speaking_are_on() {
    let mut pc = Pc::with(SONY);
    pc.brain.set_preferences(Preferences::default());
    let fast_up = |s: &mut PadScript| {
        for y in [-0.5, -1.0, -1.0, -0.3, 0.0] {
            s.sticks(Vec2::ZERO, Vec2::new(0.0, y));
        }
    };
    pc.play(|s| {
        fast_up(s);
        s.wait_ms(300)
    });
    assert_eq!((pc.brain.mode(), pc.log.len()), (Mode::Moving, 0), "a fast flick opens nothing");
    pc.play(|s| s.down(Button::L1).wait_ms(600).up(Button::L1));
    assert_eq!((pc.brain.mode(), pc.log.len()), (Mode::Moving, 0), "nor does L1");
    assert_eq!(pc.pressed(|s| s.pull_right().release_right()), ["MouseLeft"]);
    assert_eq!(pc.pressed(|s| s.tap(Button::Top)), ["Windows+H"]);
}

#[test]
fn the_arrows_go_from_button_to_button() {
    let mut pc = Pc::with(SONY);
    pc.brain.set_preferences(with_ideas());
    let button = |x: f32, y: f32| Target::new(Area::new(x, y, x + 80.0, y + 30.0), TargetKind::Click);
    pc.targets = vec![button(400.0, 400.0), button(600.0, 400.0), button(400.0, 480.0), button(900.0, 900.0)];
    pc.pointer = Vec2::new(420.0, 410.0);
    let inside = |pc: &Pc, i: usize| pc.targets[i].area.contains(pc.pointer);
    assert!(pc.pressed(|s| s.tap(Button::DpadRight).wait_ms(200)).is_empty());
    assert!(inside(&pc, 1), "{:?}", pc.pointer);
    pc.play(|s| s.tap(Button::DpadLeft).wait_ms(200));
    assert!(inside(&pc, 0), "{:?}", pc.pointer);
    pc.play(|s| s.tap(Button::Down).wait_ms(200));
    assert!(inside(&pc, 2), "the next one below and not the one far away: {:?}", pc.pointer);
    pc.play(|s| s.tap(Button::Right));
    let at_the_edge = pc.pressed(|s| s.wait_ms(100).tap(Button::DpadLeft));
    assert!(at_the_edge.is_empty(), "nothing on that side is not a key all at once: {at_the_edge:?}");
    assert_eq!(pc.pressed(|s| s.wait_ms(900).tap(Button::DpadLeft)), ["Left"], "and later it is");
}

#[test]
fn in_a_text_the_arrows_stay_arrows() {
    let mut pc = Pc::with(SONY);
    pc.brain.set_preferences(with_ideas());
    let text = Target::new(Area::new(400.0, 400.0, 800.0, 430.0), TargetKind::Text);
    let button = Target::new(Area::new(400.0, 500.0, 480.0, 530.0), TargetKind::Click);
    pc.targets = vec![text, button];
    pc.pointer = Vec2::new(450.0, 410.0);
    assert_eq!(pc.pressed(|s| s.tap(Button::Down)), ["Down"]);
}

#[test]
fn a_page_glides_on_after_the_stick_is_let_go_and_any_button_stops_it() {
    let glided = |wishes: Preferences, then: Option<Button>| {
        let mut pc = Pc::with(SONY);
        pc.brain.set_preferences(wishes);
        pc.play(|s| {
            s.sticks(Vec2::new(0.0, 1.0), Vec2::ZERO).wait_ms(150).sticks(Vec2::ZERO, Vec2::ZERO).wait_ms(10)
        });
        let at = pc.wheel.y;
        if let Some(button) = then {
            pc.play(|s| s.tap(button));
        }
        pc.play(|s| s.wait_ms(3_000));
        let end = pc.wheel.y;
        pc.play(|s| s.wait_ms(1_000));
        assert_eq!(pc.wheel.y, end, "it comes to rest");
        end - at
    };
    assert!(glided(everything(), None).abs() < 0.5);
    let far = glided(with_ideas(), None);
    assert!((5.0..15.0).contains(&far), "{far}");
    assert!(glided(with_ideas(), Some(Button::Right)) < 3.0);
}

#[test]
fn shaking_the_stick_asks_for_the_pointer_once() {
    let mut pc = Pc::with(SONY);
    pc.brain.set_preferences(with_ideas());
    let shake = |s: &mut PadScript| {
        for i in 0..6 {
            let x = if i % 2 == 0 { 0.9 } else { -0.9 };
            s.sticks(Vec2::ZERO, Vec2::new(x, 0.1)).wait_ms(80);
        }
        s.sticks(Vec2::ZERO, Vec2::ZERO).wait_ms(20);
    };
    pc.play(|s| {
        shake(s);
        s
    });
    assert_eq!(pc.brain.searches(), 1);
    // Steering to and fro is not shaking.
    pc.play(|s| {
        for i in 0..8 {
            let x = if i % 2 == 0 { 0.8 } else { -0.8 };
            s.sticks(Vec2::ZERO, Vec2::new(x, 0.0)).wait_ms(400);
        }
        s.sticks(Vec2::ZERO, Vec2::ZERO)
    });
    assert_eq!(pc.brain.searches(), 1);
}

#[test]
fn the_sticks_carry_a_window_until_a_button_puts_it_down() {
    let mut pc = Pc::with(SONY);
    let mut wishes = everything();
    wishes.layout.set(Button::Top, Does::Carry);
    pc.brain.set_preferences(wishes);
    pc.play(|s| s.tap(Button::Top).wait_ms(20));
    assert_eq!(pc.brain.mode(), Mode::Carrying);
    let pointer = pc.pointer;
    pc.play(|s| {
        s.sticks(Vec2::ZERO, Vec2::new(1.0, 0.0)).wait_ms(500).sticks(Vec2::ZERO, Vec2::ZERO).wait_ms(10)
    });
    pc.play(|s| {
        s.sticks(Vec2::new(0.0, -0.8), Vec2::ZERO).wait_ms(200).sticks(Vec2::ZERO, Vec2::ZERO).wait_ms(10)
    });
    let (by, grow) = pc.window;
    assert!((by.x / (0.5 * tune::CARRY_SPEED * 1_920.0) - 1.0).abs() < 0.08 && by.y == 0.0, "{by:?}");
    assert!(grow.y < -20.0 && grow.x == 0.0, "{grow:?}");
    assert_eq!(pc.pointer, pointer, "the pointer stays");
    assert_eq!(pc.pressed(|s| s.tap(Button::DpadLeft)), ["Windows+Left"]);
    assert!(pc.pressed(|s| s.tap(Button::Bottom).wait_ms(20)).is_empty(), "putting it down is no click");
    assert_eq!(pc.brain.mode(), Mode::Moving);
    pc.play(|s| s.tap(Button::Top).wait_ms(9_000));
    assert_eq!(pc.brain.mode(), Mode::Moving, "it ends by itself");
}

#[test]
fn the_laser_goes_on_and_off_and_never_stays_on_when_the_controller_is_off() {
    let mut pc = Pc::with(SONY);
    let mut wishes = everything();
    wishes.layout = Layout::for_slides();
    pc.brain.set_preferences(wishes);
    assert_eq!(pc.pressed(|s| s.tap(Button::Bottom)), ["PageDown"]);
    pc.play(|s| s.tap(Button::R1));
    assert!(pc.brain.laser());
    pc.tell(News::OffOrOn);
    assert!(!pc.brain.laser());
    pc.tell(News::OffOrOn);
    assert!(!pc.brain.laser());
    pc.play(|s| s.wait_ms(20).tap(Button::R1).tap(Button::R1));
    assert!(!pc.brain.laser());
}

#[test]
fn the_wheel_does_what_was_put_on_it() {
    let mut pc = Pc::with(SONY);
    let mut wishes = everything();
    wishes.slices[2] = Does::Paste;
    pc.brain.set_preferences(wishes);
    let right = |s: &mut PadScript| {
        s.down(Button::L1)
            .wait_ms(50)
            .sticks(Vec2::ZERO, Vec2::new(1.0, 0.0))
            .wait_ms(50)
            .up(Button::L1)
            .wait_ms(20);
    };
    let keys = pc.pressed(|s| {
        right(s);
        s.sticks(Vec2::ZERO, Vec2::ZERO).wait_ms(50)
    });
    assert_eq!(keys, ["Ctrl+V"]);
    wishes.slices[2] = Does::Carry;
    pc.brain.set_preferences(wishes);
    pc.play(|s| {
        right(s);
        s.sticks(Vec2::ZERO, Vec2::ZERO)
    });
    assert_eq!(pc.brain.mode(), Mode::Carrying);
}

/// The top button talks, and pastes when held; the bottom one clicks, and
/// opens the start menu when held.
fn two_jobs() -> Pc {
    let mut pc = Pc::with(SONY);
    let mut wishes = everything();
    wishes.layout.set_held(Button::Top, Does::Paste);
    wishes.layout.set_held(Button::Bottom, Does::Enter);
    wishes.layout.set_held(Button::Share, Does::Copy);
    wishes.layout.set_held(Button::Right, Does::Click);
    pc.brain.set_preferences(wishes);
    pc
}

#[test]
fn a_short_press_acts_when_let_go_and_a_hold_does_the_second_job() {
    let mut pc = two_jobs();
    assert_eq!(pc.pressed(|s| s.down(Button::Bottom).wait_ms(200)), Vec::<String>::new());
    assert_eq!(pc.pressed(|s| s.up(Button::Bottom).wait_ms(50)), ["MouseLeft"]);
    assert_eq!(pc.pressed(|s| s.down(Button::Bottom).wait_ms(500)), ["Enter"]);
    assert_eq!(pc.pressed(|s| s.wait_ms(900).up(Button::Bottom).wait_ms(50)), Vec::<String>::new(), "once");
    assert_eq!(pc.pressed(|s| s.down(Button::Share).wait_ms(500).up(Button::Share)), ["Ctrl+C"]);
    // Click as the second job stays down until the button is let go.
    pc.play(|s| s.down(Button::Right).wait_ms(500));
    assert!(pc.held.contains(&PcKey::MouseLeft));
    pc.play(|s| s.up(Button::Right).wait_ms(20));
    assert!(pc.held.is_empty());
}

#[test]
fn a_button_without_a_second_job_still_drags() {
    let mut pc = two_jobs();
    pc.play(|s| s.down(Button::Left).wait_ms(20));
    assert!(pc.held.contains(&PcKey::MouseRight), "down at once");
}

#[test]
fn holding_both_small_buttons_still_switches_off() {
    let mut pc = two_jobs();
    let keys = pc.pressed(|s| s.down(Button::Share).down(Button::Options).wait_ms(1_200));
    assert_eq!(keys, Vec::<String>::new());
    assert!(matches!(pc.brain.mode(), Mode::Off(_)), "{:?}", pc.brain.mode());
}

#[test]
fn a_real_click_teaches_the_habits_and_nothing_about_the_hand() {
    let mut brain = Brain::new(Preferences::default());
    let targets = [Target::new(Area::new(100.0, 100.0, 160.0, 130.0), TargetKind::Click)];
    let desk = Desk { pointer: Vec2::ZERO, screen: SCREEN, targets: &targets, program: 5 };
    brain.mouse_clicked(Vec2::new(900.0, 900.0), &desk);
    assert!(brain.habits().is_empty(), "nothing is there");
    brain.mouse_clicked(Vec2::new(120.0, 110.0), &desk);
    assert!(!brain.habits().is_empty());
    assert!(brain.habits().days().is_empty(), "no score for it");
}

#[test]
fn with_the_apps_own_engine_windows_is_not_called() {
    let mut pc = Pc::with(SONY);
    pc.brain.set_preferences(Preferences { own_voice: true, ..everything() });
    let keys = pc.pressed(|s| s.tap(Button::Top).tap(Button::Top).tap(Button::Top).tap(Button::Right));
    assert_eq!(keys, Vec::<String>::new(), "no Windows+H, not even when closing");
    assert_eq!(pc.brain.mode(), Mode::Moving);
    // Writing it down can take longer than speaking may sit unused.
    pc.play(|s| s.tap(Button::Top).tap(Button::Top));
    for _ in 0..3 {
        pc.play(|s| s.wait_ms(8_000)).tell(News::StillWriting);
    }
    assert_eq!(pc.brain.mode(), Mode::Writing { listening: false });
    pc.play(|s| s.wait_ms(12_000));
    assert_eq!(pc.brain.mode(), Mode::Moving);
}

#[test]
fn pressing_the_stick_goes_to_what_probably_comes_next_and_else_to_the_middle() {
    let mut pc = Pc::with(SONY);
    let at = |x: f32| Target::new(Area::new(x, 480.0, x + 80.0, 520.0), TargetKind::Click);
    pc.targets = vec![at(300.0), at(1_500.0), at(900.0)];
    let look = |pc: &mut Pc| {
        let desk = Desk { pointer: pc.pointer, screen: SCREEN, targets: &pc.targets, program: 1 };
        pc.brain.look_ahead(&desk);
        pc.brain.next_guess(pc.pointer).map(|t| t.area)
    };
    for i in 0..9 {
        pc.pointer = pc.targets[i % 2].area.middle();
        pc.play(|s| s.tap(Button::Bottom).wait_ms(50));
        assert_eq!(pc.brain.next_guess(pc.pointer), None, "a click may change everything");
    }
    assert_eq!(look(&mut pc), Some(pc.targets[1].area));
    let before = pc.pointer;
    pc.play(|s| s.wait_ms(500));
    assert_eq!(pc.pointer, before, "it never goes there by itself");
    pc.play(|s| s.tap(Button::RightStick).wait_ms(150));
    assert_eq!(pc.pointer, pc.targets[1].area.middle());
    assert!(pc.log.iter().all(|key| key == "MouseLeft"), "and it does not click: {:?}", pc.log);
    assert_eq!(pc.brain.next_guess(pc.pointer), None, "it is there already");
    pc.play(|s| s.tap(Button::RightStick).wait_ms(150));
    assert_eq!(pc.pointer, SCREEN.middle());

    let wishes = Preferences { next: false, ..everything() };
    pc.brain.set_preferences(wishes);
    assert_eq!(look(&mut pc), None, "only for those who want it");
    pc.pointer = pc.targets[0].area.middle();
    pc.play(|s| s.tap(Button::RightStick).wait_ms(150));
    assert_eq!(pc.pointer, SCREEN.middle());
}
