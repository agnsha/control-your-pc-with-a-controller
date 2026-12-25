//! Lists the made-up swipes that are read wrong, to see what kind they are.
//!
//! `cargo run --release -p words --example misread -- normal`

use pretend::{Chance, Hand};
use words::{Guesser, Made, Request};

fn main() -> Result<(), words::BadWordList> {
    let guesser = Guesser::english()?;
    let kind = std::env::args().nth(1).unwrap_or_default();
    let (hand, blind) = match kind.as_str() {
        "careful" => (Hand::CAREFUL, false),
        "hasty" => (Hand::HASTY, false),
        "blind" => (Hand::BLIND, true),
        _ => (Hand::NORMAL, false),
    };
    let mut chance = Chance::new(2024);
    let (mut right, mut offered, mut total) = (0, 0, 0);
    for phrase in include_str!("../../trial/data/phrases.txt").lines() {
        let mut previous: Option<String> = None;
        for word in phrase.split(' ') {
            if pretend::stops(word).len() > 1 {
                let path = pretend::swipe(word, hand, &mut chance);
                let request =
                    Request { id: 0, previous: previous.clone(), made: Made::Swipe { path, blind } };
                let words = guesser.answer(&request).words;
                total += 1;
                offered += u32::from(words.iter().any(|w| w.eq_ignore_ascii_case(word)));
                if words.first().is_some_and(|w| w.eq_ignore_ascii_case(word)) {
                    right += 1;
                } else {
                    println!("{} [{word}] read as {words:?}", previous.as_deref().unwrap_or("^"));
                }
            }
            previous = Some(word.to_owned());
        }
    }
    println!("{right} of {total} first, {offered} offered");
    Ok(())
}
