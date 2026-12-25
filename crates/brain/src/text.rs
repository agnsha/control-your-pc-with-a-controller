//! Turns letters, swipes and picked guesses into text.

use crate::Output;
use model::tuning::typing as tune;
use model::{TextEdit, Vec2};
use words::{Guess, LETTERS, Made, Press, Request};

/// Capitals for what is typed next.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Shift {
    /// Small letters.
    #[default]
    Off,
    /// One capital, then small letters again.
    Once,
    /// Capitals until switched off.
    Caps,
}

/// Where a guess is shown, matching the D-pad button that picks it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    /// Second best, on the left.
    Left,
    /// Best, in the middle. After a swipe this one is already typed.
    Middle,
    /// Third best, on the right.
    Right,
}

/// The guesses on show.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Offers {
    /// Best first.
    words: Vec<String>,
    /// Which one is in the text already.
    typed: Option<usize>,
}

impl Offers {
    const ORDER: [Slot; 3] = [Slot::Middle, Slot::Left, Slot::Right];

    /// The word in a slot, and whether it is in the text already.
    #[must_use]
    pub fn at(&self, slot: Slot) -> Option<(&str, bool)> {
        let index = Self::index(slot);
        self.words.get(index).map(|w| (w.as_str(), self.typed == Some(index)))
    }

    fn index(slot: Slot) -> usize {
        Self::ORDER.iter().position(|s| *s == slot).unwrap_or(0)
    }
}

/// The last thing a guess put into the text, so it can be taken back.
#[derive(Clone, Debug)]
struct Change {
    inserted: String,
    removed: String,
    owed_space_before: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Waiting {
    Swipe(u64),
    Letters(u64),
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Composer {
    /// The end of the text typed so far. Lives in memory only.
    line: String,
    /// Where each letter of the unfinished word was pressed.
    presses: Vec<Press>,
    /// A whole word was typed, so the next one needs a space first.
    owed_space: bool,
    shift: Shift,
    offers: Offers,
    last: Option<Change>,
    asked: u64,
    waiting: Option<Waiting>,
    next: Option<[f32; LETTERS]>,
    missed: bool,
}

/// Marks that end a word: no space before, a space after.
const CLOSING: &str = ",.?!;:)]}";
/// Marks inside a word: no space on either side.
const JOINING: &str = "'-/_@\\";

impl Composer {
    pub(crate) const fn shift(&self) -> Shift {
        self.shift
    }

    pub(crate) const fn offers(&self) -> &Offers {
        &self.offers
    }

    pub(crate) const fn next_letters(&self) -> Option<&[f32; LETTERS]> {
        self.next.as_ref()
    }

    /// True after a swipe that matched no word, until something else happens.
    pub(crate) const fn missed(&self) -> bool {
        self.missed
    }

    pub(crate) const fn cycle_shift(&mut self) {
        self.shift = match self.shift {
            Shift::Off => Shift::Once,
            Shift::Once => Shift::Caps,
            Shift::Caps => Shift::Off,
        };
    }

    /// One character, with where it was aimed.
    pub(crate) fn letter(&mut self, typed: char, press: Press, out: &mut Output) {
        self.settle();
        let closing = CLOSING.contains(typed);
        if self.owed_space && !closing && !JOINING.contains(typed) {
            self.add(" ", out);
        }
        self.owed_space &= closing;
        if self.word().is_empty() {
            self.presses.clear();
        }
        self.presses.push(press);
        self.add(typed.encode_utf8(&mut [0; 4]), out);
        if typed.is_alphabetic() && self.shift == Shift::Once {
            self.shift = Shift::Off;
        }
        self.ask_about_word(out);
    }

    pub(crate) fn space(&mut self, out: &mut Output) {
        self.settle();
        self.owed_space = false;
        self.add(" ", out);
        self.ask_about_word(out);
    }

    pub(crate) fn enter(&mut self, out: &mut Output) {
        out.actions.push(TextEdit::Enter);
        *self = Self { asked: self.asked, shift: self.shift, ..Self::default() };
        self.ask_about_word(out);
    }

    /// Forgets everything, as when typing starts somewhere else.
    pub(crate) fn start_fresh(&mut self, out: &mut Output) {
        *self = Self { asked: self.asked, ..Self::default() };
        self.ask_about_word(out);
    }

    /// A finished swipe. The word follows when the guess comes back.
    pub(crate) fn swiped(&mut self, path: Vec<Vec2>, blind: bool, out: &mut Output) {
        self.settle();
        let previous = self.word_before(!self.word().is_empty());
        self.ask(Waiting::Swipe, previous, Made::Swipe { path, blind }, out);
    }

    pub(crate) fn answer(&mut self, guess: Guess, out: &mut Output) {
        match self.waiting {
            Some(Waiting::Swipe(id)) if id == guess.id => {
                self.waiting = None;
                let Some(best) = guess.words.first() else {
                    self.missed = true;
                    return;
                };
                let best = self.capitals(best);
                self.replace(0, &best, out);
                self.offers = Offers { words: guess.words, typed: Some(0) };
            }
            Some(Waiting::Letters(id)) if id == guess.id => {
                self.waiting = None;
                self.offers = Offers { words: guess.words, typed: None };
                self.next = guess.next;
            }
            // An answer to something that is no longer in question.
            Some(_) | None => {}
        }
    }

    /// Takes one of the guesses on show.
    pub(crate) fn pick(&mut self, slot: Slot, out: &mut Output) {
        let index = Offers::index(slot);
        if self.offers.typed == Some(index) {
            return;
        }
        let Some(word) = self.offers.words.get(index).cloned() else { return };
        let word = self.capitals(&word);
        if self.offers.typed.is_some() {
            // Another reading of the last swipe: swap the word, keep the rest.
            if let Some(change) = self.last.take() {
                let old = change.inserted.trim_start().chars().count();
                self.take_away(old, out);
                self.add(&word, out);
                let space = if change.inserted.starts_with(' ') { " " } else { "" };
                self.last = Some(Change { inserted: format!("{space}{word}"), ..change });
                self.offers.typed = Some(index);
            }
        } else {
            let unfinished = self.word().chars().count();
            self.settle();
            self.replace(unfinished, &word, out);
            self.ask_about_word(out);
        }
    }

    /// Takes back the last guess that was typed or picked.
    pub(crate) fn undo(&mut self, out: &mut Output) {
        let Some(change) = self.last.take() else { return };
        self.settle();
        self.take_away(change.inserted.chars().count(), out);
        self.add(&change.removed, out);
        self.owed_space = change.owed_space_before;
        self.ask_about_word(out);
    }

    /// Backspace: a whole word right after a guess, otherwise one character.
    pub(crate) fn backspace(&mut self, out: &mut Output) {
        match (self.waiting, &self.last) {
            // The swipe has not been read yet: just drop it.
            (Some(Waiting::Swipe(_)), _) => self.settle(),
            (_, Some(change)) => {
                let count = change.inserted.chars().count();
                self.owed_space = change.owed_space_before;
                self.settle();
                self.take_away(count, out);
            }
            (_, None) => self.erase_one(out),
        }
        self.ask_about_word(out);
    }

    /// A held Backspace goes on one character at a time.
    pub(crate) fn repeat_backspace(&mut self, out: &mut Output) {
        self.erase_one(out);
        self.ask_about_word(out);
    }

    fn erase_one(&mut self, out: &mut Output) {
        self.settle();
        self.owed_space = false;
        self.take_away(1, out);
        self.presses.truncate(self.word().chars().count());
    }

    /// Whatever was pending no longer fits what happens next.
    fn settle(&mut self) {
        self.waiting = None;
        self.next = None;
        self.missed = false;
        self.last = None;
        self.offers = Offers::default();
    }

    /// Puts in a whole word in place of the last `count` characters.
    fn replace(&mut self, count: usize, word: &str, out: &mut Output) {
        let owed_space_before = self.owed_space;
        let removed = self.take_away(count, out);
        let needs_space = !self.line.is_empty() && !self.line.ends_with(char::is_whitespace);
        let inserted = if needs_space { format!(" {word}") } else { word.to_owned() };
        self.add(&inserted, out);
        self.presses.clear();
        self.owed_space = true;
        self.last = Some(Change { inserted, removed, owed_space_before });
    }

    fn capitals(&mut self, word: &str) -> String {
        match self.shift {
            Shift::Off => word.to_owned(),
            Shift::Caps => word.to_uppercase(),
            Shift::Once => {
                self.shift = Shift::Off;
                let mut chars = word.chars();
                chars.next().map_or_else(String::new, |first| first.to_uppercase().chain(chars).collect())
            }
        }
    }

    fn add(&mut self, text: &str, out: &mut Output) {
        if text.is_empty() {
            return;
        }
        self.line.push_str(text);
        let extra = self.line.chars().count().saturating_sub(tune::REMEMBERED_TEXT);
        if extra > 0 {
            self.line = self.line.chars().skip(extra).collect();
        }
        out.actions.push(TextEdit::Type(text.to_owned()));
    }

    /// Removes characters and returns the ones it knew about.
    fn take_away(&mut self, count: usize, out: &mut Output) -> String {
        if count == 0 {
            return String::new();
        }
        let keep = self.line.chars().count().saturating_sub(count);
        let at = self.line.char_indices().nth(keep).map_or(self.line.len(), |(i, _)| i);
        out.actions.push(TextEdit::Erase(count));
        self.line.split_off(at)
    }

    /// The unfinished word, empty between words.
    fn word(&self) -> &str {
        if self.owed_space {
            return "";
        }
        self.line.rsplit(char::is_whitespace).next().unwrap_or("")
    }

    /// The word before the one being typed, or `None` at a sentence start.
    fn word_before(&self, unfinished_counts: bool) -> Option<String> {
        let mut finished = self.line.as_str();
        if !unfinished_counts {
            finished = finished.strip_suffix(self.word()).unwrap_or(finished);
        }
        let word = finished.split_whitespace().next_back()?;
        let bare = word.trim_matches(|c: char| !c.is_alphanumeric());
        (!bare.is_empty() && !word.ends_with(['.', '?', '!'])).then(|| bare.to_owned())
    }

    fn ask_about_word(&mut self, out: &mut Output) {
        let word = self.word();
        let presses = if word.chars().count() == self.presses.len() {
            Some(self.presses.clone())
        } else {
            // Part of a guessed word was erased: act as if it had been typed.
            word.chars()
                .map(|c| {
                    let key = keys::Key::for_char(c.to_ascii_lowercase())?;
                    Some(Press { at: key.center(), key })
                })
                .collect::<Option<Vec<_>>>()
        };
        // Numbers and symbols have no guesses.
        let Some(presses) = presses.filter(|_| word.chars().all(|c| c.is_alphabetic() || c == '\'')) else {
            return;
        };
        self.presses.clone_from(&presses);
        let previous = self.word_before(false);
        self.ask(Waiting::Letters, previous, Made::Presses(presses), out);
    }

    fn ask(&mut self, waiting: fn(u64) -> Waiting, previous: Option<String>, made: Made, out: &mut Output) {
        self.asked += 1;
        self.waiting = Some(waiting(self.asked));
        out.ask = Some(Request { id: self.asked, previous, made });
    }
}

#[cfg(test)]
mod tests;
