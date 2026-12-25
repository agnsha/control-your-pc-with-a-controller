//! Thousands of random readings: nothing may crash, get stuck or lose count.

use brain::{Brain, Chord, Desk, Does, Layout, Method, Mode, News, Output, Preferences, Shortcut, Typist};
use model::{
    Action, Area, ButtonSet, MenuStep, PadAbilities, PadId, PadRecord, PcKey, Target, TargetKind, TextEdit,
    Touch, Vec2,
};
use proptest::prelude::*;
use std::collections::BTreeSet;
use words::{Guess, LETTERS};

#[derive(Clone, Debug)]
enum Happening {
    Reading {
        record: PadRecord,
        moved: Vec2,
    },
    /// The guesser answers the newest question, or an older one.
    Answer {
        late: bool,
        words: Vec<String>,
    },
    PadLost,
    /// Typing starts somewhere else.
    FreshStart,
}

fn travel() -> impl Strategy<Value = f32> {
    prop_oneof![Just(0.0_f32), Just(1.0), 0.0..1.0_f32]
}

fn reading() -> impl Strategy<Value = Happening> {
    let place = || (0.0..1.0_f32, 0.0..1.0_f32).prop_map(|(x, y)| Vec2::new(x, y));
    let stick = || (-1.0..1.0_f32, -1.0..1.0_f32).prop_map(|(x, y)| Vec2::new(x, y));
    let buttons = prop_oneof![3 => Just(0_u32), 2 => 0..(1_u32 << 17), 5 => (0..17_u32).prop_map(|b| 1 << b)];
    (buttons, stick(), stick(), travel(), travel(), proptest::option::of(place()), stick(), 0..600_000_u64)
        .prop_map(|(buttons, left, right, left_trigger, right_trigger, finger, moved, gap)| {
            Happening::Reading {
                record: PadRecord {
                    time_us: gap,
                    buttons: ButtonSet::from_bits(buttons),
                    left_stick: left,
                    right_stick: right,
                    left_trigger,
                    right_trigger,
                    touches: [finger.map(|at| Touch { at }), None],
                    ..PadRecord::at_rest(PadId(1), 0)
                },
                moved: moved * 12.0,
            }
        })
}

fn happening() -> impl Strategy<Value = Happening> {
    prop_oneof![
        12 => reading(),
        3 => (any::<bool>(), proptest::collection::vec("[a-z']{1,8}", 0..3))
            .prop_map(|(late, words)| Happening::Answer { late, words }),
        1 => Just(Happening::PadLost),
        1 => Just(Happening::FreshStart),
    ]
}

/// A text box that refuses to erase what is not there.
#[derive(Default)]
struct TextBox {
    text: String,
    erased_too_much: bool,
}

impl TextBox {
    fn apply(&mut self, out: &Output) {
        for action in &out.actions {
            match action {
                TextEdit::Type(text) => self.text.push_str(text),
                TextEdit::Enter => self.text.clear(),
                TextEdit::Erase(count) => {
                    // Backspace on an empty line is a person's choice; more
                    // than one at a time is only ever a guess being replaced.
                    self.erased_too_much |= *count > 1 && *count > self.text.chars().count();
                    for _ in 0..*count {
                        self.text.pop();
                    }
                }
            }
        }
    }
}

fn method() -> impl Strategy<Value = Method> {
    prop_oneof![
        Just(Method::GyroPress),
        Just(Method::GyroSwipe),
        Just(Method::TouchpadSwipe),
        Just(Method::TwoSticks),
        Just(Method::KeyByKey)
    ]
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 1500, failure_persistence: None, ..ProptestConfig::default() })]

    #[test]
    fn any_input_keeps_the_text_in_step(
        method in method(),
        speed in 0..9_usize,
        happenings in proptest::collection::vec(happening(), 1..120),
    ) {
        let mut typist = Typist::new(method, speed);
        let mut page = TextBox::default();
        let (mut time_us, mut newest, mut asked) = (0, 0, 0);
        for happening in happenings {
            let out = match happening {
                Happening::Reading { mut record, moved } => {
                    time_us += record.time_us;
                    record.time_us = time_us;
                    typist.step(&record, moved)
                }
                Happening::Answer { late, words } => {
                    let id = if late { newest / 2 } else { newest };
                    typist.answer(Guess { id, words, next: Some([1.0 / LETTERS as f32; LETTERS]) })
                }
                Happening::FreshStart => {
                    page.text.clear();
                    typist.start_fresh()
                }
                Happening::PadLost => {
                    typist.drop_input();
                    Output::default()
                }
            };
            page.apply(&out);
            if let Some(ask) = &out.ask {
                prop_assert!(ask.id > newest, "question numbers must grow");
                newest = ask.id;
                asked += 1;
            }
            prop_assert!(!page.erased_too_much, "erased text it had not typed");
            let view = typist.view();
            prop_assert!(view.pointer.is_none_or(|p| keys::keep_inside(p) == p));
        }
        // Whatever happened, a fresh start leaves nothing pressed or pending.
        typist.start_fresh();
        let rest = PadRecord::at_rest(PadId(1), time_us + 1);
        prop_assert!(typist.step(&rest, Vec2::ZERO).actions.is_empty());
        prop_assert!(typist.step(&rest, Vec2::ZERO).actions.is_empty());
        prop_assert!(typist.view().trail.is_empty());
        prop_assert!(asked <= newest);
    }
}

fn news() -> impl Strategy<Value = News> {
    prop_oneof![
        any::<bool>().prop_map(|gyro| News::PadBack(PadAbilities {
            gyro,
            touchpad: gyro,
            ..PadAbilities::default()
        })),
        Just(News::PadLost),
        Just(News::OtherWindow),
        any::<bool>().prop_map(News::Game),
        any::<bool>().prop_map(News::Locked),
        Just(News::OffOrOn),
        any::<bool>().prop_map(News::Listening),
    ]
}

/// A PC that notices keys pressed twice, and anything sent while off.
#[derive(Default)]
struct Pc {
    pointer: Vec2,
    held: BTreeSet<PcKey>,
    wrong: Option<String>,
}

impl Pc {
    fn apply(&mut self, actions: &[Action], mode: Mode, screen: Area) {
        let mut let_go = false;
        for action in actions {
            let fine = match action {
                Action::Down(key) => self.held.insert(*key),
                Action::Up(key) => {
                    self.held.remove(key);
                    true
                }
                Action::ReleaseAll => {
                    self.held.clear();
                    true
                }
                Action::MoveBy(by) => {
                    self.pointer = screen.keep_inside(self.pointer + *by);
                    by.is_finite()
                }
                Action::MoveTo(at) => {
                    self.pointer = *at;
                    screen.contains(*at)
                }
                Action::Open(which) => *which < 8 && !matches!(mode, Mode::Off(_)),
                Action::NextScreen => {
                    self.pointer = screen.middle();
                    !matches!(mode, Mode::Off(_))
                }
                Action::Scroll(by) => by.is_finite(),
                Action::Window { by, grow } => by.is_finite() && grow.is_finite() && mode == Mode::Carrying,
                Action::CloseWindow => !matches!(mode, Mode::Off(_)),
                Action::Feel(_) => continue,
                Action::Menu(chore) => match chore {
                    MenuStep::Close => true,
                    MenuStep::Open
                    | MenuStep::Up
                    | MenuStep::Down
                    | MenuStep::Left
                    | MenuStep::Right
                    | MenuStep::GroupBefore
                    | MenuStep::GroupAfter
                    | MenuStep::Choose => mode == Mode::Menu || mode == Mode::Moving,
                },
                Action::Edit(_) => mode == Mode::Typing,
            };
            // The last thing before it goes off may be to stop Windows from
            // listening. After letting go of everything nothing may follow.
            let ending = (matches!(action, Action::Down(PcKey::Windows | PcKey::H) | Action::Up(_))
                && !let_go)
                || *action == Action::Menu(MenuStep::Close);
            let_go |= *action == Action::ReleaseAll;
            let quiet = !matches!(mode, Mode::Off(_)) || *action == Action::ReleaseAll || ending;
            if !fine || !quiet {
                self.wrong.get_or_insert(format!("{action:?} in {mode:?}"));
            }
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 1500, failure_persistence: None, ..ProptestConfig::default() })]

    #[test]
    fn any_input_leaves_no_key_stuck(
        happenings in proptest::collection::vec(
            prop_oneof![9 => reading().prop_map(Ok), 1 => news().prop_map(Err)], 1..150),
        lock_on in any::<bool>(),
        layout in proptest::collection::vec(0..Does::ALL.len(), Layout::BUTTONS.len()),
        held in proptest::collection::vec(proptest::option::of(0..Does::ALL.len()), Layout::BUTTONS.len()),
        slices in proptest::array::uniform8(0..Does::ALL.len()),
        ideas in proptest::array::uniform3(any::<bool>()),
        usual in any::<bool>(),
        places in proptest::collection::vec((0.0..1800.0_f32, 0.0..1000.0_f32, 1.0..120.0_f32, 1.0..80.0_f32), 0..12),
    ) {
        let screen = Area::new(0.0, 0.0, 1920.0, 1080.0);
        let targets: Vec<Target> = places
            .into_iter()
            .map(|(x, y, w, h)| Target::new(Area::new(x, y, x + w, y + h), TargetKind::Click))
            .collect();
        let [hop, glide, find] = ideas;
        let slices = slices.map(|i| Does::ALL[i]);
        let mut wishes = Preferences {
            lock_on, swipes: true, wheel: true, gestures: true, hop, glide, find, slices, ..Preferences::default()
        };
        for (button, does) in Layout::BUTTONS.into_iter().zip(layout).filter(|_| !usual) {
            wishes.layout.set(button, Does::ALL[does]);
        }
        for (button, does) in Layout::BUTTONS.into_iter().zip(held) {
            wishes.layout.set_held(button, does.map_or(Does::Nothing, |d| Does::ALL[d]));
        }
        let keys = Chord::parse("Ctrl+Shift+T").map_or(Shortcut::Unset, Shortcut::Keys);
        wishes.shortcuts = [keys, Shortcut::Open, Shortcut::Unset, keys, Shortcut::Open, keys, keys, keys];
        let mut brain = Brain::new(wishes);
        let mut pc = Pc::default();
        let mut time_us = 0;
        brain.happened(News::PadBack(PadAbilities { gyro: true, touchpad: true, ..PadAbilities::default() }));
        for happening in happenings {
            let decision = match happening {
                Ok(Happening::Reading { mut record, moved }) => {
                    time_us += record.time_us;
                    record.time_us = time_us;
                    let desk = Desk { pointer: pc.pointer, screen, targets: &targets, program: 0 };
                    brain.step(&record, moved, &desk)
                }
                Ok(_) => continue,
                Err(news) => brain.happened(news),
            };
            pc.apply(&decision.actions, brain.mode(), screen);
            prop_assert!(pc.wrong.is_none(), "{:?}", pc.wrong);
            prop_assert!(!matches!(brain.mode(), Mode::Off(_)) || pc.held.is_empty(), "off, but holding keys");
        }
        // With the thumbs off the controller nothing can stay down.
        let desk = Desk { pointer: pc.pointer, screen, targets: &targets, program: 0 };
        let rest = PadRecord::at_rest(PadId(1), time_us + 1);
        let decision = brain.step(&rest, Vec2::ZERO, &desk);
        pc.apply(&decision.actions, brain.mode(), screen);
        // Except the left button under drag lock, which a lost controller ends.
        let meant = brain.dragging() && pc.held.iter().eq([&PcKey::MouseLeft]);
        prop_assert!(meant || pc.held.is_empty(), "still down: {:?}", pc.held);
        let decision = brain.happened(News::PadLost);
        pc.apply(&decision.actions, brain.mode(), screen);
        prop_assert!(pc.held.is_empty() && !brain.dragging(), "lost, but holding {:?}", pc.held);
    }
}
