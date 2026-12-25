//! Guesses words from swipes and presses.
//!
//! Works on its own, away from the input path: a slow guess never delays a
//! press. Everything stays in memory; nothing here writes or sends text.

mod data;
mod press;
mod swipe;

pub use data::BadWordList;
use data::WordList;
use keys::Key;
use model::Vec2;
use model::tuning::guess as tune;

/// Letters of the alphabet.
pub const LETTERS: usize = 26;

/// One question for the guesser.
#[derive(Clone, Debug, PartialEq)]
pub struct Request {
    /// Counts up; an answer to an older question is thrown away.
    pub id: u64,
    /// The word before this one, or `None` at the start of a sentence.
    pub previous: Option<String>,
    /// What the hand did.
    pub made: Made,
}

/// What the hand did.
#[derive(Clone, Debug, PartialEq)]
pub enum Made {
    /// One movement through all the letters.
    Swipe {
        /// Where the pointer went, in key widths.
        path: Vec<Vec2>,
        /// True when the person could not see where they started.
        blind: bool,
    },
    /// Letters picked one by one so far. Empty between words.
    Presses(Vec<Press>),
}

/// One letter picked on its own.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Press {
    /// Where the pointer was, in key widths.
    pub at: Vec2,
    /// The key that was typed for it.
    pub key: Key,
}

/// The answer to one [`Request`].
#[derive(Clone, Debug, PartialEq)]
pub struct Guess {
    /// The number of the question.
    pub id: u64,
    /// Best first, at most [`tune::OFFERED`].
    pub words: Vec<String>,
    /// How likely each letter is to come next, adding up to 1. Only for
    /// presses, and only when the word so far is a known beginning.
    pub next: Option<[f32; LETTERS]>,
}

/// Knows the words and how often they follow each other.
#[derive(Clone, Debug)]
pub struct Guesser {
    list: WordList,
}

impl Guesser {
    /// Loads the English list built into the app.
    ///
    /// # Errors
    /// If the list inside the app is damaged.
    pub fn english() -> Result<Self, BadWordList> {
        Self::from_bytes(include_bytes!("../data/english.bin"))
    }

    /// Loads a list from memory.
    ///
    /// # Errors
    /// If the bytes are not a complete word list.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, BadWordList> {
        Ok(Self { list: WordList::read(bytes)? })
    }

    /// Answers one question.
    #[must_use]
    pub fn answer(&self, request: &Request) -> Guess {
        let (words, next) = match &request.made {
            Made::Swipe { path, blind } => {
                (swipe::guess(&self.list, request.previous.as_deref(), path, *blind), None)
            }
            Made::Presses(presses) => press::guess(&self.list, request.previous.as_deref(), presses),
        };
        Guess { id: request.id, words, next }
    }

    /// True if the word is on the list, in any mix of capitals.
    #[must_use]
    pub fn knows(&self, word: &str) -> bool {
        self.list.find(word).is_some()
    }
}

/// Keeps the few cheapest words seen so far.
#[derive(Debug)]
struct Best {
    keep: usize,
    /// Cheapest first.
    found: Vec<(f32, usize)>,
}

impl Best {
    fn new(keep: usize) -> Self {
        Self { keep, found: Vec::with_capacity(keep + 1) }
    }

    /// A word costing this much or more would not be kept.
    fn limit(&self) -> f32 {
        if self.found.len() < self.keep {
            f32::INFINITY
        } else {
            self.found.last().map_or(f32::INFINITY, |(cost, _)| *cost)
        }
    }

    fn offer(&mut self, cost: f32, word: usize) {
        if cost >= self.limit() || !cost.is_finite() {
            return;
        }
        let place = self.found.partition_point(|(c, _)| *c <= cost);
        self.found.insert(place, (cost, word));
        self.found.truncate(self.keep);
    }

    fn spellings(&self, list: &WordList) -> Vec<String> {
        self.found.iter().map(|(_, w)| list.spelling(*w).to_owned()).collect()
    }
}

#[cfg(test)]
mod tests;
