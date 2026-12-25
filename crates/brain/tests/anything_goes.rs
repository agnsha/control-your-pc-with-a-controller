//! Thousands of random readings: nothing may crash, get stuck or lose count.

use brain::{Method, Output, Typist};
use model::{Action, ButtonSet, PadId, PadRecord, Touch, Vec2};
use proptest::prelude::*;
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
                Action::Type(text) => self.text.push_str(text),
                Action::Enter => self.text.clear(),
                Action::Erase(count) => {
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
