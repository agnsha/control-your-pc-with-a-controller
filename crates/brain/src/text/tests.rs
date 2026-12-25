use super::*;
use keys::Key;

/// A composer with the text it has really produced.
#[derive(Default)]
struct Desk {
    composer: Composer,
    text: String,
    asked: Option<Request>,
}

impl Desk {
    fn act(&mut self, step: impl FnOnce(&mut Composer, &mut Output)) -> &mut Self {
        let mut out = Output::default();
        step(&mut self.composer, &mut out);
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
        if out.ask.is_some() {
            self.asked = out.ask;
        }
        self
    }

    fn type_letters(&mut self, text: &str) -> &mut Self {
        for c in text.chars() {
            let key = Key::for_char(c.to_ascii_lowercase()).unwrap_or(keys::nearest(Vec2::ZERO));
            self.act(|t, out| t.letter(c, Press { at: key.center(), key }, out));
        }
        self
    }

    fn reply(&mut self, words: &[&str]) -> &mut Self {
        let id = self.asked.as_ref().unwrap().id;
        let words = words.iter().map(|w| (*w).to_owned()).collect();
        self.act(|t, out| t.answer(Guess { id, words, next: None }, out))
    }

    fn swipe(&mut self, words: &[&str]) -> &mut Self {
        self.act(|t, out| t.swiped(vec![Vec2::ZERO], false, out)).reply(words)
    }

    fn previous(&self) -> Option<&str> {
        self.asked.as_ref().unwrap().previous.as_deref()
    }
}

#[test]
fn swiped_words_get_spaces_between_them_but_not_at_the_end() {
    let mut desk = Desk::default();
    desk.swipe(&["see"]).swipe(&["you", "your"]).swipe(&["soon"]);
    assert_eq!(desk.text, "see you soon");
}

#[test]
fn a_space_pressed_after_a_swipe_is_not_doubled() {
    let mut desk = Desk::default();
    desk.swipe(&["see"]).act(Composer::space).swipe(&["you"]);
    assert_eq!(desk.text, "see you");
}

#[test]
fn marks_follow_a_swiped_word_without_a_space() {
    let mut desk = Desk::default();
    desk.swipe(&["yes"]).type_letters(",").swipe(&["it"]).type_letters("'s").swipe(&["me"]);
    assert_eq!(desk.text, "yes, it's me");
}

#[test]
fn a_letter_after_a_swiped_word_starts_a_new_word() {
    let mut desk = Desk::default();
    desk.swipe(&["see"]).type_letters("u");
    assert_eq!(desk.text, "see u");
}

#[test]
fn picking_another_reading_swaps_only_that_word() {
    let mut desk = Desk::default();
    desk.swipe(&["see"]).swipe(&["you", "your", "yours"]);
    desk.act(|t, out| t.pick(Slot::Right, out));
    assert_eq!(desk.text, "see yours");
    assert_eq!(desk.composer.offers().at(Slot::Right), Some(("yours", true)));
    desk.act(|t, out| t.pick(Slot::Left, out)).act(|t, out| t.pick(Slot::Left, out));
    assert_eq!(desk.text, "see your");
}

#[test]
fn backspace_right_after_a_swipe_removes_the_whole_word_and_its_space() {
    let mut desk = Desk::default();
    desk.swipe(&["see"]).swipe(&["you"]).act(Composer::backspace);
    assert_eq!(desk.text, "see");
    desk.swipe(&["me"]);
    assert_eq!(desk.text, "see me");
}

#[test]
fn a_second_backspace_removes_single_characters() {
    let mut desk = Desk::default();
    desk.swipe(&["see"]).swipe(&["you"]).act(Composer::backspace).act(Composer::backspace);
    assert_eq!(desk.text, "se");
}

#[test]
fn backspace_before_the_guess_arrives_drops_the_swipe() {
    let mut desk = Desk::default();
    desk.act(|t, out| t.swiped(vec![Vec2::ZERO], false, out));
    let swipe_id = desk.asked.as_ref().unwrap().id;
    desk.act(Composer::backspace);
    desk.act(|t, out| t.answer(Guess { id: swipe_id, words: vec!["late".into()], next: None }, out));
    assert_eq!(desk.text, "");
}

#[test]
fn a_late_guess_for_an_old_swipe_is_thrown_away() {
    let mut desk = Desk::default();
    desk.act(|t, out| t.swiped(vec![Vec2::ZERO], false, out));
    let old = desk.asked.as_ref().unwrap().id;
    desk.act(|t, out| t.swiped(vec![Vec2::ZERO], false, out));
    desk.act(|t, out| t.answer(Guess { id: old, words: vec!["old".into()], next: None }, out));
    assert_eq!(desk.text, "");
    desk.reply(&["new"]);
    assert_eq!(desk.text, "new");
}

#[test]
fn picking_a_finished_word_replaces_the_letters_typed_so_far() {
    let mut desk = Desk::default();
    desk.type_letters("see tomo").reply(&["tomorrow", "tomorrow's"]);
    desk.act(|t, out| t.pick(Slot::Middle, out));
    assert_eq!(desk.text, "see tomorrow");
    desk.type_letters("x");
    assert_eq!(desk.text, "see tomorrow x");
}

#[test]
fn undo_brings_back_the_letters_a_pick_replaced() {
    let mut desk = Desk::default();
    desk.type_letters("tomo").reply(&["tomorrow"]);
    desk.act(|t, out| t.pick(Slot::Middle, out)).act(Composer::undo);
    assert_eq!(desk.text, "tomo");
    desk.type_letters("r");
    assert_eq!(desk.text, "tomor");
}

#[test]
fn undo_with_nothing_to_undo_does_nothing() {
    let mut desk = Desk::default();
    desk.type_letters("ab").act(Composer::undo);
    assert_eq!(desk.text, "ab");
}

#[test]
fn shift_gives_one_capital_and_twice_gives_capitals_until_off() {
    let mut desk = Desk::default();
    desk.composer.cycle_shift();
    desk.swipe(&["hello"]).swipe(&["there"]);
    desk.composer.cycle_shift();
    desk.composer.cycle_shift();
    desk.swipe(&["now"]).swipe(&["please"]);
    desk.composer.cycle_shift();
    desk.swipe(&["ok"]);
    assert_eq!(desk.text, "Hello there NOW PLEASE ok");
}

#[test]
fn the_guesser_is_told_the_word_before() {
    let mut desk = Desk::default();
    desk.type_letters("s");
    assert_eq!(desk.previous(), None);
    desk.swipe(&["see"]);
    assert_eq!(desk.previous(), Some("s"));
    desk.act(Composer::space);
    assert_eq!(desk.previous(), Some("see"));
    desk.type_letters("y");
    assert_eq!(desk.previous(), Some("see"));
    desk.type_letters(".").act(Composer::space).type_letters("n");
    assert_eq!(desk.previous(), None);
}

#[test]
fn a_swipe_that_matches_nothing_types_nothing_and_says_so() {
    let mut desk = Desk::default();
    desk.type_letters("a").act(Composer::space).swipe(&[]);
    assert_eq!(desk.text, "a ");
    assert!(desk.composer.missed());
    desk.swipe(&["bee"]);
    assert!(!desk.composer.missed());
}

#[test]
fn erasing_part_of_a_guessed_word_keeps_guesses_coming() {
    let mut desk = Desk::default();
    desk.swipe(&["cats"]).act(Composer::space).act(Composer::backspace).act(Composer::backspace);
    assert_eq!(desk.text, "cat");
    let Made::Presses(presses) = &desk.asked.as_ref().unwrap().made else { panic!("asked about a swipe") };
    assert_eq!(presses.len(), 3);
}

#[test]
fn numbers_ask_for_no_guesses() {
    let mut desk = Desk::default();
    desk.act(|t, out| t.start_fresh(out));
    desk.asked = None;
    desk.type_letters("42");
    assert_eq!(desk.asked, None);
}

#[test]
fn enter_starts_a_new_line_with_nothing_owed() {
    let mut desk = Desk::default();
    desk.swipe(&["see"]).act(Composer::enter).swipe(&["you"]);
    assert_eq!(desk.text, "see\nyou");
}

#[test]
fn only_the_end_of_a_long_text_is_remembered() {
    let mut desk = Desk::default();
    for _ in 0..200 {
        desk.swipe(&["word"]);
    }
    assert!(desk.composer.line.chars().count() <= tune::REMEMBERED_TEXT);
    assert_eq!(desk.text.split(' ').count(), 200);
}

#[test]
fn capitals_stay_on_after_enter() {
    let mut desk = Desk::default();
    desk.composer.cycle_shift();
    desk.composer.cycle_shift();
    desk.act(Composer::enter);
    assert_eq!(desk.composer.shift(), Shift::Caps);
}

#[test]
fn a_mark_typed_after_plain_letters_owes_no_space() {
    let mut desk = Desk::default();
    desk.type_letters("ok,x");
    assert_eq!(desk.text, "ok,x");
}

#[test]
fn a_late_answer_about_letters_changes_nothing() {
    let mut desk = Desk::default();
    desk.type_letters("a");
    let old = desk.asked.as_ref().unwrap().id;
    desk.type_letters("b");
    desk.act(|t, out| t.answer(Guess { id: old, words: vec!["as".into()], next: Some([0.1; LETTERS]) }, out));
    assert_eq!(desk.composer.offers().at(Slot::Middle), None);
    assert_eq!(desk.composer.next_letters(), None);
}
