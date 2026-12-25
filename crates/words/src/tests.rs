use super::*;
use pretend::{Chance, Hand};
use std::sync::OnceLock;

fn english() -> &'static Guesser {
    static LIST: OnceLock<Guesser> = OnceLock::new();
    LIST.get_or_init(|| Guesser::english().unwrap())
}

fn swiped(previous: Option<&str>, path: Vec<Vec2>, blind: bool) -> Vec<String> {
    let request = Request { id: 1, previous: previous.map(str::to_owned), made: Made::Swipe { path, blind } };
    english().answer(&request).words
}

fn pressed(previous: Option<&str>, typed: &str) -> Guess {
    let presses =
        typed.chars().map(|c| Key::for_char(c).unwrap()).map(|key| Press { at: key.center(), key }).collect();
    english().answer(&Request { id: 9, previous: previous.map(str::to_owned), made: Made::Presses(presses) })
}

const PHRASES: &str = include_str!("../../trial/data/phrases.txt");

/// Share of words whose first guess, and whose first three guesses, are right.
fn accuracy(hand: Hand, blind: bool) -> (f32, f32) {
    let mut chance = Chance::new(2024);
    let (mut first, mut offered, mut total) = (0, 0, 0);
    for phrase in PHRASES.lines() {
        let mut previous: Option<&str> = None;
        for word in phrase.split(' ') {
            if pretend::stops(word).len() > 1 {
                let guesses = swiped(previous, pretend::swipe(word, hand, &mut chance), blind);
                let same = |g: &String| g.eq_ignore_ascii_case(word);
                first += u32::from(guesses.first().is_some_and(same));
                offered += u32::from(guesses.iter().any(same));
                total += 1;
            }
            previous = Some(word);
        }
    }
    (first as f32 / total as f32, offered as f32 / total as f32)
}

// The four tests below hold floors: what the matcher reached with made-up
// swipes, less about two points. Accuracy may rise, and may not fall below.

#[test]
fn careful_swipes_are_almost_always_read_right() {
    let (first, offered) = accuracy(Hand::CAREFUL, false);
    println!("careful: first {first:.3}, offered {offered:.3}");
    assert!(first >= 0.95 && offered >= 0.99, "{first} {offered}");
}

#[test]
fn ordinary_swipes_are_mostly_read_right() {
    let (first, offered) = accuracy(Hand::NORMAL, false);
    println!("normal: first {first:.3}, offered {offered:.3}");
    assert!(first >= 0.90 && offered >= 0.96, "{first} {offered}");
}

#[test]
fn hasty_swipes_still_work() {
    let (first, offered) = accuracy(Hand::HASTY, false);
    println!("hasty: first {first:.3}, offered {offered:.3}");
    assert!(first >= 0.69 && offered >= 0.82, "{first} {offered}");
}

#[test]
fn a_swipe_in_slightly_the_wrong_place_is_forgiven_on_the_touchpad() {
    let (first, offered) = accuracy(Hand::BLIND, true);
    println!("blind: first {first:.3}, offered {offered:.3}");
    assert!(first >= 0.77 && offered >= 0.88, "{first} {offered}");
}

#[test]
fn the_word_before_settles_words_with_the_same_path() {
    // "to" and "too" are the same swipe.
    let path = pretend::swipe("to", Hand::CAREFUL, &mut Chance::new(1));
    assert_eq!(swiped(Some("going"), path.clone(), false)[0], "to");
    assert_eq!(swiped(Some("far"), path, false)[0], "too");
}

#[test]
fn names_and_days_keep_their_capitals() {
    let path = pretend::swipe("monday", Hand::CAREFUL, &mut Chance::new(1));
    assert_eq!(swiped(Some("on"), path, false)[0], "Monday");
}

#[test]
fn short_forms_get_their_apostrophe() {
    let path = pretend::swipe("dont", Hand::CAREFUL, &mut Chance::new(1));
    assert_eq!(swiped(Some("i"), path, false)[0], "don't");
}

#[test]
fn odd_swipes_give_no_guess_and_no_crash() {
    let nan = Vec2::new(f32::NAN, 0.0);
    for path in [vec![], vec![Vec2::ZERO], vec![Vec2::ZERO; 50], vec![nan, Vec2::ZERO, nan]] {
        assert_eq!(swiped(None, path.clone(), false), Vec::<String>::new(), "{path:?}");
        assert_eq!(swiped(None, path, true), Vec::<String>::new());
    }
}

#[test]
fn a_very_long_swipe_is_answered_quickly() {
    let mut chance = Chance::new(3);
    let stops: Vec<Vec2> = (0..60).map(|_| Vec2::new(chance.unit() * 10.0, chance.unit() * 3.0)).collect();
    let path = pretend::follow(&stops, Hand::NORMAL, &mut chance);
    let started = std::time::Instant::now();
    swiped(Some("the"), path, true);
    assert!(started.elapsed().as_millis() < 100, "{:?}", started.elapsed());
}

#[test]
fn guesses_for_ordinary_swipes_take_under_thirty_milliseconds() {
    let mut chance = Chance::new(5);
    // The apps unpack the word list when they start, not at the first word.
    swiped(None, pretend::swipe("warm", Hand::NORMAL, &mut chance), true);
    let mut slowest = std::time::Duration::ZERO;
    for word in ["the", "tomorrow", "restarting", "was", "instructions", "we", "poor"] {
        for blind in [false, true] {
            let path = pretend::swipe(word, Hand::NORMAL, &mut chance);
            let started = std::time::Instant::now();
            swiped(Some("the"), path, blind);
            slowest = slowest.max(started.elapsed());
        }
    }
    println!("slowest guess: {slowest:?}");
    assert!(slowest.as_millis() < 30, "{slowest:?}");
}

#[test]
fn words_are_finished_from_their_first_letters() {
    assert!(pressed(Some("see"), "tomo").words.contains(&"tomorrow".to_owned()));
    assert!(pressed(Some("thank"), "y").words.contains(&"you".to_owned()));
}

#[test]
fn a_wrong_neighbouring_letter_is_corrected() {
    let words = pressed(Some("the"), "statiom").words;
    assert_eq!(words[0], "station", "{words:?}");
}

#[test]
fn the_word_already_typed_is_not_offered_again() {
    assert!(!pressed(Some("the"), "station").words.contains(&"station".to_owned()));
    assert!(pressed(Some("i"), "dont").words.contains(&"don't".to_owned()));
}

#[test]
fn between_words_it_offers_what_often_comes_next() {
    let words = pressed(Some("thank"), "").words;
    assert_eq!(words[0], "you", "{words:?}");
}

#[test]
fn the_next_letter_follows_the_word_so_far() {
    let next = pressed(Some("the"), "q").next.unwrap();
    let u = usize::from(b'u' - b'a');
    assert!(next[u] > 0.4, "{}", next[u]);
    assert!((next.iter().sum::<f32>() - 1.0).abs() < 0.01);
    assert!(next.iter().all(|p| *p > 0.0));
}

#[test]
fn unknown_beginnings_give_no_next_letter() {
    assert_eq!(pressed(None, "xqzj").next, None);
}

#[test]
fn an_answer_carries_the_number_of_its_question() {
    assert_eq!(pressed(None, "a").id, 9);
}

#[test]
fn a_damaged_list_is_refused() {
    let good = include_bytes!("../data/english.bin");
    assert!(Guesser::from_bytes(good).is_ok());
    for bad in [&good[..0], &good[..3], &good[..100], &good[..good.len() - 1], &good[1..]] {
        assert_eq!(Guesser::from_bytes(bad).err(), Some(BadWordList));
    }
    let mut longer = good.to_vec();
    longer.push(0);
    assert!(Guesser::from_bytes(&longer).is_err());
}

#[test]
fn the_test_phrases_use_known_words() {
    let unknown: Vec<&str> = PHRASES.split_whitespace().filter(|w| !english().knows(w)).collect();
    assert_eq!(unknown, Vec::<&str>::new());
}

#[test]
fn slurs_are_never_guessed() {
    let blocked = include_str!("../../../tools/build-words/lists/blocked.txt");
    for word in blocked.lines().filter(|l| !l.starts_with('#')) {
        assert!(!english().knows(word));
    }
}
