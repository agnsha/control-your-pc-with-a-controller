use super::*;
use motion::Motion;
use pretend::PadScript;
use words::Made;

/// Feeds a script through motion and typing, and keeps the text it makes.
struct Bench {
    script: PadScript,
    motion: Motion,
    typist: Typist,
    text: String,
    asks: Vec<Request>,
}

impl Bench {
    fn new(method: Method) -> Self {
        let mut bench = Self {
            script: PadScript::new(),
            motion: Motion::new(),
            typist: Typist::new(method, tune::DEFAULT_AIM_SPEED),
            text: String::new(),
            asks: Vec::new(),
        };
        bench.play(|s| s.wait_ms(20));
        bench
    }

    fn play(&mut self, write: impl FnOnce(&mut PadScript) -> &mut PadScript) -> &mut Self {
        write(&mut self.script);
        for record in self.script.take() {
            let moved = record.motion.map_or(Vec2::ZERO, |m| self.motion.step(&m, record.time_us));
            let out = self.typist.step(&record, moved);
            self.apply(out);
        }
        self
    }

    fn apply(&mut self, out: Output) {
        for action in out.actions {
            match action {
                TextEdit::Type(text) => self.text.push_str(&text),
                TextEdit::Erase(count) => {
                    for _ in 0..count {
                        self.text.pop();
                    }
                }
                TextEdit::Enter => self.text.push('\n'),
            }
        }
        self.asks.extend(out.ask);
    }

    /// Tilts until the pointer is on a key.
    fn aim_at(&mut self, letter: char) -> &mut Self {
        let by = Key::for_char(letter).unwrap().center() - self.typist.pointer;
        self.play(|s| s.aim_by(by * tune::DEGREES_PER_KEY[tune::DEFAULT_AIM_SPEED], 200).wait_ms(60))
    }

    fn swipes(&self) -> Vec<&Vec<Vec2>> {
        self.asks
            .iter()
            .filter_map(|r| match &r.made {
                Made::Swipe { path, .. } => Some(path),
                Made::Presses(_) => None,
            })
            .collect()
    }
}

#[test]
fn tilting_to_a_key_and_pulling_the_trigger_types_it() {
    let mut bench = Bench::new(Method::GyroPress);
    for letter in "hey".chars() {
        bench.aim_at(letter).play(|s| s.pull_right().release_right());
    }
    assert_eq!(bench.text, "hey");
}

#[test]
fn the_bottom_button_types_too() {
    let mut bench = Bench::new(Method::GyroPress);
    bench.aim_at('q').play(|s| s.tap(Button::Bottom));
    assert_eq!(bench.text, "q");
}

#[test]
fn trigger_and_button_together_are_one_press() {
    let mut bench = Bench::new(Method::GyroPress);
    bench.aim_at('q').play(|s| s.pull_right().down(Button::Bottom).release_right().up(Button::Bottom));
    assert_eq!(bench.text, "q");
}

#[test]
fn the_jolt_of_pulling_the_trigger_does_not_change_the_key() {
    let mut bench = Bench::new(Method::GyroPress);
    bench.aim_at('g');
    // A pull that knocks the pad by almost a whole key.
    let mut pull = PadScript::new();
    pull.pull_right();
    let jolt = Vec2::new(tune::DEGREES_PER_KEY[tune::DEFAULT_AIM_SPEED] * 0.9 / 15.0, 0.0);
    for mut record in pull.take() {
        record.time_us += 10_000_000;
        let out = bench.typist.step(&record, jolt);
        bench.apply(out);
    }
    assert_eq!(bench.text, "g");
}

#[test]
fn holding_and_sweeping_makes_one_swipe_that_starts_on_the_first_key() {
    let mut bench = Bench::new(Method::GyroSwipe);
    bench.aim_at('t').play(|s| s.pull_right());
    bench.aim_at('o').play(|s| s.release_right());
    assert_eq!(bench.text, "", "nothing is typed until the guess is back");
    let swipes = bench.swipes();
    assert_eq!(swipes.len(), 1);
    assert_eq!(keys::nearest(swipes[0][0]).types(Layer::Letters), 't');
    assert_eq!(keys::nearest(*swipes[0].last().unwrap()).types(Layer::Letters), 'o');
}

#[test]
fn a_short_press_in_swipe_mode_types_one_letter() {
    let mut bench = Bench::new(Method::GyroSwipe);
    bench.aim_at('a').play(|s| s.pull_right().aim_by(Vec2::new(0.8, 0.0), 60).release_right());
    assert_eq!(bench.text, "a");
    assert!(bench.swipes().is_empty());
}

#[test]
fn the_left_trigger_freezes_the_pointer_so_hands_can_move_back() {
    let mut bench = Bench::new(Method::GyroPress);
    bench.aim_at('p').play(|s| s.pull_left());
    let frozen_at = bench.typist.pointer;
    assert!(bench.typist.view().frozen);
    bench.play(|s| s.aim_by(Vec2::new(-20.0, 5.0), 300));
    assert_eq!(bench.typist.pointer, frozen_at);
    bench.play(|s| s.release_left().aim_by(Vec2::new(-5.0, 0.0), 200));
    assert!(bench.typist.pointer.x < frozen_at.x - 1.0);
}

#[test]
fn pressing_the_right_stick_puts_the_pointer_back_in_the_middle() {
    let mut bench = Bench::new(Method::GyroPress);
    bench.aim_at('q').play(|s| s.tap(Button::RightStick));
    assert!(bench.typist.pointer.distance(keys::middle()) < 0.01);
}

#[test]
fn the_pointer_never_leaves_the_keyboard() {
    let mut bench = Bench::new(Method::GyroPress);
    bench.play(|s| s.aim_by(Vec2::new(400.0, 400.0), 500));
    assert_eq!(bench.typist.pointer, Vec2::new(keys::WIDTH, keys::HEIGHT));
}

#[test]
fn each_trigger_types_the_key_of_its_own_thumb() {
    let mut bench = Bench::new(Method::TwoSticks);
    bench.play(|s| s.sticks(Vec2::new(-1.0, 0.0), Vec2::new(0.7, -0.7)));
    bench.play(|s| s.pull_left().release_left().pull_right().release_right());
    assert_eq!(bench.text, "ap");
}

#[test]
fn sticks_that_are_let_go_type_the_home_keys() {
    let mut bench = Bench::new(Method::TwoSticks);
    bench.play(|s| s.pull_left().release_left().pull_right().release_right());
    assert_eq!(bench.text, "dk");
}

#[test]
fn a_thumb_that_slips_while_squeezing_does_not_change_the_key() {
    let mut bench = Bench::new(Method::TwoSticks);
    bench.play(|s| s.sticks(Vec2::new(-1.0, 0.0), Vec2::ZERO));
    let mut slip = PadScript::new();
    slip.pull_left();
    for (i, mut record) in slip.take().into_iter().enumerate() {
        record.time_us += 10_000_000;
        record.left_stick = Vec2::new(-1.0 + i as f32 * 0.1, 0.0);
        let out = bench.typist.step(&record, Vec2::ZERO);
        bench.apply(out);
    }
    assert_eq!(bench.text, "a");
}

fn on_touchpad(letter: char) -> Vec2 {
    let at = Key::for_char(letter).unwrap().center();
    let edge = tune::TOUCH_MARGIN;
    Vec2::new((at.x + edge) / (keys::WIDTH + 2.0 * edge), (at.y + edge) / (keys::HEIGHT + 2.0 * edge))
}

#[test]
fn sliding_a_finger_on_the_touchpad_swipes_without_any_button() {
    let mut bench = Bench::new(Method::TouchpadSwipe);
    bench.play(|s| {
        for i in 0..=30 {
            s.finger(Some(on_touchpad('t').lerp(on_touchpad('o'), i as f32 / 30.0)));
        }
        s.finger(None)
    });
    assert_eq!(bench.swipes().len(), 1);
    assert!(matches!(bench.asks[0].made, Made::Swipe { blind: true, .. }));
}

#[test]
fn a_second_finger_never_bends_a_swipe() {
    let straight = |i: i32| Some(on_touchpad('t').lerp(on_touchpad('o'), i as f32 / 30.0));
    let mut bench = Bench::new(Method::TouchpadSwipe);
    let palm = Some(Vec2::new(0.95, 0.95));
    bench.play(|s| s.fingers(None, straight(0)));
    for i in 1..=30 {
        // The palm lands on the place of the first finger in the middle.
        bench.play(|s| s.fingers(palm.filter(|_| i > 10), straight(i)));
    }
    bench.play(|s| s.fingers(palm, None).wait_ms(100).fingers(None, None));
    let swipes = bench.swipes();
    assert_eq!(swipes.len(), 1);
    let row = Key::for_char('t').unwrap().center().y;
    assert!(swipes[0].iter().all(|p| (p.y - row).abs() < 0.1), "{swipes:?}");
}

#[test]
fn resting_a_finger_on_the_touchpad_types_nothing() {
    let mut bench = Bench::new(Method::TouchpadSwipe);
    bench.play(|s| s.finger(Some(on_touchpad('g'))).wait_ms(300).finger(None));
    assert!(bench.asks.is_empty());
    assert_eq!(bench.text, "");
}

#[test]
fn clicking_the_touchpad_types_the_letter_under_the_finger_once() {
    let mut bench = Bench::new(Method::TouchpadSwipe);
    bench.play(|s| s.finger(Some(on_touchpad('g'))).wait_ms(100).tap(Button::Touchpad));
    // Sliding away afterwards belongs to the same touch and is no swipe.
    bench.play(|s| s.finger(Some(on_touchpad('p'))).wait_ms(50).finger(None));
    assert_eq!(bench.text, "g");
    assert!(bench.swipes().is_empty());
}

#[test]
fn space_backspace_and_enter_have_their_buttons() {
    let mut bench = Bench::new(Method::GyroPress);
    bench.aim_at('a').play(|s| s.tap(Button::Bottom).tap(Button::Top).tap(Button::Bottom));
    bench.play(|s| s.tap(Button::Bottom).tap(Button::Left).tap(Button::Options));
    assert_eq!(bench.text, "a a\n");
}

#[test]
fn holding_backspace_repeats_after_a_pause() {
    let mut bench = Bench::new(Method::GyroPress);
    bench.aim_at('a');
    for _ in 0..12 {
        bench.play(|s| s.tap(Button::Bottom));
    }
    bench.play(|s| s.down(Button::Left).wait_ms(300));
    assert_eq!(bench.text.len(), 11);
    bench.play(|s| s.wait_ms(400));
    assert!((5..=8).contains(&bench.text.len()), "{}", bench.text.len());
}

#[test]
fn the_shoulder_buttons_give_capitals_and_symbols() {
    let mut bench = Bench::new(Method::GyroPress);
    bench.aim_at('q').play(|s| s.tap(Button::R1).tap(Button::Bottom).tap(Button::Bottom));
    bench.play(|s| s.down(Button::L1).tap(Button::Bottom).up(Button::L1).tap(Button::Bottom));
    assert_eq!(bench.text, "Qq1q");
}

#[test]
fn share_and_options_together_are_not_enter() {
    let mut bench = Bench::new(Method::GyroPress);
    bench.play(|s| s.down(Button::Options).down(Button::Share).up(Button::Options).up(Button::Share));
    bench.play(|s| s.down(Button::Share).down(Button::Options).up(Button::Share).up(Button::Options));
    assert_eq!(bench.text, "");
}

#[test]
fn buttons_held_from_before_do_nothing_until_pressed_again() {
    let mut bench = Bench::new(Method::GyroPress);
    bench.aim_at('q').play(|s| s.down(Button::Options).pull_right());
    bench.text.clear();
    bench.typist.start_fresh();
    bench.play(|s| s.wait_ms(30).release_right().up(Button::Options));
    assert_eq!(bench.text, "");
    bench.play(|s| s.pull_right());
    assert_eq!(bench.text, "q");
}

#[test]
fn losing_the_controller_mid_swipe_drops_the_word() {
    let mut bench = Bench::new(Method::GyroSwipe);
    bench.aim_at('t').play(|s| s.pull_right());
    bench.aim_at('o');
    bench.typist.drop_input();
    bench.play(|s| s.release_right().wait_ms(50));
    assert!(bench.swipes().is_empty());
    assert_eq!(bench.text, "");
}

#[test]
fn a_swipe_held_for_minutes_does_not_grow_without_end() {
    let mut bench = Bench::new(Method::GyroSwipe);
    bench.play(|s| s.pull_right());
    for _ in 0..200 {
        bench.play(|s| s.aim_by(Vec2::new(25.0, 0.0), 200).aim_by(Vec2::new(-25.0, 0.0), 200));
    }
    assert!(bench.typist.trail.len() <= tune::TRAIL_MOST);
}

#[test]
fn key_by_key_hops_with_the_d_pad_and_repeats_while_held() {
    let mut bench = Bench::new(Method::KeyByKey);
    // Starts on the middle key, G or H.
    let start = bench.typist.hover;
    bench.play(|s| s.tap(Button::DpadRight).tap(Button::Up).tap(Button::Bottom));
    assert_eq!(bench.typist.hover, start.beside(1, -1));
    assert_eq!(bench.text, start.beside(1, -1).types(Layer::Letters).to_string());
    bench.play(|s| s.down(Button::DpadLeft).wait_ms(700).up(Button::DpadLeft));
    let hops = start.beside(1, -1).on_grid().x - bench.typist.hover.on_grid().x;
    assert!((4.0..=6.0).contains(&hops), "{hops}");
}

#[test]
fn key_by_key_shows_no_guesses_because_the_d_pad_is_busy() {
    let mut bench = Bench::new(Method::KeyByKey);
    bench.play(|s| s.tap(Button::Bottom));
    let id = bench.asks.last().unwrap().id;
    let words = vec!["good".to_owned()];
    bench.typist.answer(Guess { id, words, next: None });
    assert_eq!(bench.typist.view().offers.at(Slot::Middle), None);
}

#[test]
fn a_swipe_tells_when_it_began() {
    let mut bench = Bench::new(Method::GyroSwipe);
    bench.aim_at('t');
    let mut began = None;
    let mut script = PadScript::new();
    script.pull_right().wait_ms(100).aim_by(Vec2::new(10.0, 0.0), 300).release_right();
    for mut record in script.take() {
        record.time_us += 50_000_000;
        let moved = record.motion.map_or(Vec2::ZERO, |m| bench.motion.step(&m, record.time_us));
        began = began.or(bench.typist.step(&record, moved).swipe_began_us);
    }
    let pressed_after = began.unwrap() - 51_000_000;
    assert!((20_000..60_000).contains(&pressed_after), "{pressed_after}");
}

/// Answers the newest question with these words.
fn reply(bench: &mut Bench, words: &[&str], likely: Option<char>) {
    let next = likely.map(|c| {
        let mut next = [0.01; words::LETTERS];
        next[(c as usize) - ('a' as usize)] = 0.75;
        next
    });
    let words = words.iter().map(|w| (*w).to_owned()).collect();
    let id = bench.asks.last().unwrap().id;
    let out = bench.typist.answer(Guess { id, words, next });
    bench.apply(out);
}

#[test]
fn a_swiped_word_is_typed_when_the_guess_arrives_and_the_d_pad_swaps_it() {
    let mut bench = Bench::new(Method::GyroSwipe);
    bench.aim_at('t').play(|s| s.pull_right());
    bench.aim_at('o').play(|s| s.release_right());
    reply(&mut bench, &["to", "too", "tip"], None);
    assert_eq!(bench.text, "to");
    assert_eq!(bench.typist.view().offers.at(Slot::Middle), Some(("to", true)));
    bench.play(|s| s.tap(Button::DpadRight));
    assert_eq!(bench.text, "tip");
    bench.play(|s| s.tap(Button::DpadLeft));
    assert_eq!(bench.text, "too");
    bench.play(|s| s.tap(Button::Down));
    assert_eq!(bench.text, "");
}

#[test]
fn with_symbols_held_the_d_pad_picks_nothing() {
    let mut bench = Bench::new(Method::GyroPress);
    bench.aim_at('t').play(|s| s.tap(Button::Bottom));
    reply(&mut bench, &["the"], None);
    bench.play(|s| s.down(Button::L1).tap(Button::Up).up(Button::L1));
    assert_eq!(bench.text, "t");
    bench.play(|s| s.tap(Button::Up));
    assert_eq!(bench.text, "the");
}

#[test]
fn the_highlight_leans_towards_the_likely_letter_as_soon_as_it_is_known() {
    let mut bench = Bench::new(Method::GyroPress);
    bench.aim_at('w').play(|s| s.tap(Button::Bottom));
    bench.typist.pointer = Key::for_char('w').unwrap().center() + Vec2::new(0.42, 0.0);
    bench.play(|s| s.wait_ms(4));
    assert_eq!(bench.typist.view().lit, [Key::for_char('w').unwrap()]);
    reply(&mut bench, &[], Some('e'));
    assert_eq!(bench.typist.view().lit, [Key::for_char('e').unwrap()]);
    // With symbols shown, letters say nothing about the next key.
    bench.play(|s| s.down(Button::L1));
    assert_eq!(bench.typist.view().lit, [Key::for_char('w').unwrap()]);
}

#[test]
fn the_highlighted_keys_follow_the_thumbs() {
    let mut bench = Bench::new(Method::TwoSticks);
    bench.play(|s| s.sticks(Vec2::new(-1.0, 0.0), Vec2::new(0.0, -1.0)));
    let lit: String = bench.typist.view().lit.iter().map(|k| k.types(Layer::Letters)).collect();
    assert_eq!(lit, "ai");
    assert_eq!(bench.typist.view().pointer, None);
}

#[test]
fn the_touchpad_shows_a_pointer_only_while_a_finger_is_down() {
    let mut bench = Bench::new(Method::TouchpadSwipe);
    assert_eq!(bench.typist.view().pointer, None);
    bench.play(|s| s.finger(Some(on_touchpad('g'))));
    let view = bench.typist.view();
    assert!(view.pointer.unwrap().distance(Key::for_char('g').unwrap().center()) < 0.01);
    assert_eq!(view.lit, [Key::for_char('g').unwrap()]);
    bench.play(|s| s.finger(None));
    assert_eq!(bench.typist.view().pointer, None);
}

#[test]
fn clicking_the_touchpad_in_the_middle_of_a_swipe_types_no_letter() {
    let mut bench = Bench::new(Method::TouchpadSwipe);
    bench.play(|s| {
        for i in 0..=30 {
            s.finger(Some(on_touchpad('t').lerp(on_touchpad('o'), i as f32 / 30.0)));
        }
        s.tap(Button::Touchpad).finger(None)
    });
    assert_eq!(bench.text, "");
    assert_eq!(bench.swipes().len(), 1);
}

#[test]
fn a_long_swipe_keeps_its_whole_shape() {
    let mut bench = Bench::new(Method::GyroSwipe);
    bench.aim_at('q').play(|s| s.pull_right());
    for _ in 0..40 {
        bench.play(|s| s.aim_by(Vec2::new(20.0, 0.0), 400).aim_by(Vec2::new(-20.0, 0.0), 400));
    }
    let trail = &bench.typist.trail;
    assert!(trail.len() > tune::TRAIL_MOST / 4, "{} points", trail.len());
    let widest = trail.windows(2).map(|w| w[0].distance(w[1])).fold(0.0, f32::max);
    assert!(widest < 1.0, "a hole of {widest} keys");
    assert_eq!(keys::nearest(trail[0]).types(Layer::Letters), 'q', "the start is kept");
}

#[test]
fn key_by_key_works_with_the_left_stick_in_all_four_directions() {
    let mut bench = Bench::new(Method::KeyByKey);
    let start = bench.typist.hover;
    let mut push = |x: f32, y: f32| {
        bench.play(|s| s.sticks(Vec2::new(x, y), Vec2::ZERO).sticks(Vec2::ZERO, Vec2::ZERO));
        bench.typist.hover
    };
    assert_eq!(push(0.9, 0.2), start.beside(1, 0));
    assert_eq!(push(-0.9, 0.2), start);
    assert_eq!(push(0.1, 0.9), start.beside(0, 1));
    assert_eq!(push(0.1, -0.9), start);
    assert_eq!(push(0.4, 0.3), start, "a small push is no hop");
}
