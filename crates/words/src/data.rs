//! The word list and its file format, written by `tools/build-words`.
//!
//! All numbers are little-endian.
//!
//! | Part | Size |
//! | --- | --- |
//! | `WRD1` | 4 |
//! | number of words, number of pairs | 4 + 4 |
//! | for each word: length, spelling, cost | 1 + n + 1 |
//! | where each row of pairs starts; row 0 is the start of a sentence | 4 × (words + 2) |
//! | for each pair: second word, cost | 2 + 1 |
//!
//! A cost is minus the natural log of a probability, in steps of 0.08.

use keys::Key;
use model::tuning::guess as tune;
use std::collections::HashMap;

const COST_STEP: f32 = 0.08;
const PAIR_BYTES: usize = 3;

/// The word list could not be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BadWordList;

impl std::fmt::Display for BadWordList {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the word list is damaged")
    }
}
impl std::error::Error for BadWordList {}

#[derive(Clone, Debug)]
struct Word {
    spelling: Box<str>,
    cost: f32,
    /// Letters only, so "don't" is typed as "dont".
    letters: Box<[Key]>,
    /// The same without repeats next to each other, for swipes.
    stops: Box<[Key]>,
}

#[derive(Clone, Debug)]
pub(crate) struct WordList {
    words: Vec<Word>,
    by_spelling: HashMap<String, usize>,
    row_starts: Vec<usize>,
    pairs: Vec<(u16, f32)>,
}

/// What came before the word being guessed.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Before<'a> {
    /// A word that is not on the list.
    Unknown,
    /// The words known to follow, in order.
    Row(&'a [(u16, f32)]),
}

impl WordList {
    pub(crate) fn read(bytes: &[u8]) -> Result<Self, BadWordList> {
        let mut rest = Bytes(bytes);
        if rest.take(4)? != b"WRD1" {
            return Err(BadWordList);
        }
        let (word_count, pair_count) = (rest.number()?, rest.number()?);
        if word_count > usize::from(u16::MAX) || pair_count > bytes.len() {
            return Err(BadWordList);
        }
        let mut words = Vec::with_capacity(word_count);
        let mut by_spelling = HashMap::with_capacity(word_count);
        for index in 0..word_count {
            let len = usize::from(rest.byte()?);
            let spelling = std::str::from_utf8(rest.take(len)?).map_err(|_| BadWordList)?;
            let cost = f32::from(rest.byte()?) * COST_STEP;
            let word = Word::new(spelling, cost).ok_or(BadWordList)?;
            by_spelling.insert(spelling.to_ascii_lowercase(), index);
            words.push(word);
        }
        let row_starts = (0..word_count + 2).map(|_| rest.number()).collect::<Result<Vec<_>, _>>()?;
        if !row_starts.is_sorted() || row_starts.last() != Some(&pair_count) {
            return Err(BadWordList);
        }
        let mut pairs = Vec::with_capacity(pair_count);
        for entry in rest.take(pair_count * PAIR_BYTES)?.chunks_exact(PAIR_BYTES) {
            let [low, high, cost] = entry else { return Err(BadWordList) };
            pairs.push((u16::from_le_bytes([*low, *high]), f32::from(*cost) * COST_STEP));
        }
        if rest.0.is_empty() { Ok(Self { words, by_spelling, row_starts, pairs }) } else { Err(BadWordList) }
    }

    pub(crate) fn find(&self, word: &str) -> Option<usize> {
        self.by_spelling.get(&word.to_ascii_lowercase()).copied()
    }

    pub(crate) fn spelling(&self, word: usize) -> &str {
        self.words.get(word).map_or("", |w| &w.spelling)
    }

    /// Every word with the keys a finger presses for it.
    pub(crate) fn by_letters(&self) -> impl Iterator<Item = (usize, &[Key])> {
        self.words.iter().enumerate().map(|(i, w)| (i, &*w.letters))
    }

    /// Every word with the keys a swipe passes through.
    pub(crate) fn by_stops(&self) -> impl Iterator<Item = (usize, &[Key])> {
        self.words.iter().enumerate().map(|(i, w)| (i, &*w.stops))
    }

    pub(crate) fn stops(&self, word: usize) -> &[Key] {
        self.words.get(word).map_or(&[], |w| &w.stops)
    }

    pub(crate) fn before(&self, previous: Option<&str>) -> Before<'_> {
        let row = match previous {
            None => 0,
            Some(word) => match self.find(word) {
                Some(index) => index + 1,
                None => return Before::Unknown,
            },
        };
        let start = self.row_starts.get(row).copied().unwrap_or(0);
        let end = self.row_starts.get(row + 1).copied().unwrap_or(start);
        self.pairs.get(start..end).map_or(Before::Unknown, Before::Row)
    }

    /// How surprising the word is after what came before.
    pub(crate) fn cost(&self, before: Before<'_>, word: usize) -> f32 {
        let alone = self.words.get(word).map_or(f32::INFINITY, |w| w.cost);
        match before {
            Before::Unknown => alone,
            Before::Row(row) => row
                .binary_search_by_key(&word, |(second, _)| usize::from(*second))
                .ok()
                .and_then(|place| row.get(place))
                .map_or(alone + tune::UNSEEN_PAIR_COST, |(_, cost)| *cost),
        }
    }
}

impl Word {
    fn new(spelling: &str, cost: f32) -> Option<Self> {
        let letters = spelling
            .chars()
            .filter(|c| *c != '\'')
            .map(|c| Key::for_char(c.to_ascii_lowercase()).filter(|k| k.is_letter()))
            .collect::<Option<Vec<_>>>()?;
        let mut stops = letters.clone();
        stops.dedup();
        (!letters.is_empty()).then(|| Self {
            spelling: spelling.into(),
            cost,
            letters: letters.into(),
            stops: stops.into(),
        })
    }
}

struct Bytes<'a>(&'a [u8]);

impl<'a> Bytes<'a> {
    fn take(&mut self, len: usize) -> Result<&'a [u8], BadWordList> {
        let (head, tail) = self.0.split_at_checked(len).ok_or(BadWordList)?;
        self.0 = tail;
        Ok(head)
    }

    fn byte(&mut self) -> Result<u8, BadWordList> {
        self.take(1)?.first().copied().ok_or(BadWordList)
    }

    fn number(&mut self) -> Result<usize, BadWordList> {
        let bytes: [u8; 4] = self.take(4)?.try_into().map_err(|_| BadWordList)?;
        usize::try_from(u32::from_le_bytes(bytes)).map_err(|_| BadWordList)
    }
}
