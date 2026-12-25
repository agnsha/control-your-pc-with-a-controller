use model::TextEdit;
use model::tuning::trial as tune;

/// One phrase being copied.
#[derive(Clone, Debug)]
pub struct Attempt {
    wanted: String,
    typed: String,
    erased: usize,
    began_us: Option<u64>,
    /// The first character was typed with one stroke that took no time.
    first_is_free: bool,
    last_change_us: u64,
}

impl Attempt {
    /// Starts with an empty line. The clock waits for the first movement.
    #[must_use]
    pub fn new(wanted: &str) -> Self {
        Self {
            wanted: wanted.to_owned(),
            typed: String::new(),
            erased: 0,
            began_us: None,
            first_is_free: false,
            last_change_us: 0,
        }
    }

    /// The phrase to copy.
    #[must_use]
    pub fn wanted(&self) -> &str {
        &self.wanted
    }

    /// What is on the line so far.
    #[must_use]
    pub fn typed(&self) -> &str {
        &self.typed
    }

    /// Starts the clock at the first press or touch. A swiped word appears
    /// only when it is finished, so waiting for text would hide its time.
    pub fn hand_moved(&mut self, now_us: u64) {
        self.began_us.get_or_insert(now_us);
    }

    /// Changes the line. Returns true when the person pressed Enter.
    pub fn apply(&mut self, actions: &[TextEdit], now_us: u64) -> bool {
        let mut entered = false;
        for action in actions {
            match action {
                TextEdit::Type(text) => {
                    if self.began_us.is_none() {
                        self.began_us = Some(now_us);
                        self.first_is_free = true;
                    }
                    self.typed.push_str(text);
                    self.last_change_us = now_us;
                }
                TextEdit::Erase(count) => {
                    for _ in 0..*count {
                        if self.typed.pop().is_some() {
                            self.erased += 1;
                            self.last_change_us = now_us;
                        }
                    }
                }
                TextEdit::Enter => entered = true,
            }
        }
        entered
    }

    /// Seconds since the clock started, to show progress.
    #[must_use]
    pub fn running(&self, now_us: u64) -> f64 {
        self.began_us.map_or(0.0, |began| now_us.saturating_sub(began) as f64 / 1_000_000.0)
    }

    /// The numbers for this phrase, or `None` if nothing was typed.
    #[must_use]
    pub fn finish(&self) -> Option<Tally> {
        let began = self.began_us?;
        let typed = self.typed.trim_end();
        if typed.is_empty() {
            return None;
        }
        let letters = typed.chars().count();
        Some(Tally {
            phrases: 1,
            seconds: self.last_change_us.saturating_sub(began) as f64 / 1_000_000.0,
            letters: letters.saturating_sub(usize::from(self.first_is_free)),
            compared: letters.max(self.wanted.chars().count()),
            wrong: edit_distance(&self.wanted, typed),
            erased: self.erased,
        })
    }
}

/// Numbers from one or more phrases.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tally {
    /// Phrases copied.
    pub phrases: usize,
    /// Time from first movement to last change.
    pub seconds: f64,
    /// Characters that took time to type.
    pub letters: usize,
    /// Characters the mistakes are counted against.
    pub compared: usize,
    /// Characters left wrong, missing or extra.
    pub wrong: usize,
    /// Characters that were erased again.
    pub erased: usize,
}

impl Tally {
    /// Adds another phrase.
    pub fn add(&mut self, other: &Self) {
        self.phrases += other.phrases;
        self.seconds += other.seconds;
        self.letters += other.letters;
        self.compared += other.compared;
        self.wrong += other.wrong;
        self.erased += other.erased;
    }

    /// Speed in words a minute, five letters to a word.
    #[must_use]
    pub fn words_per_minute(&self) -> f32 {
        if self.seconds <= 0.0 {
            return 0.0;
        }
        self.letters as f32 / tune::LETTERS_PER_WORD / (self.seconds as f32 / 60.0)
    }

    /// Characters in 100 that were left wrong.
    #[must_use]
    pub fn left_wrong(&self) -> f32 {
        per_hundred(self.wrong, self.compared)
    }

    /// Characters in 100 that were typed and then erased.
    #[must_use]
    pub fn fixed(&self) -> f32 {
        per_hundred(self.erased, self.compared + self.erased)
    }
}

fn per_hundred(part: usize, whole: usize) -> f32 {
    if whole == 0 { 0.0 } else { 100.0 * part as f32 / whole as f32 }
}

/// Fewest single-character changes that turn one text into the other.
/// Capitals do not count as mistakes, as in the research the test follows.
fn edit_distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.to_lowercase().chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.to_lowercase().chars().enumerate() {
        let mut diagonal = i;
        let mut left = i + 1;
        if let Some(first) = row.first_mut() {
            *first = left;
        }
        for (cb, cell) in b.iter().zip(row.iter_mut().skip(1)) {
            let best = (diagonal + usize::from(ca != *cb)).min(left + 1).min(*cell + 1);
            diagonal = std::mem::replace(cell, best);
            left = best;
        }
    }
    row.last().copied().unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECOND: u64 = 1_000_000;

    fn typing(text: &str) -> Vec<TextEdit> {
        vec![TextEdit::Type(text.to_owned())]
    }

    #[test]
    fn five_letters_a_second_is_sixty_words_a_minute() {
        let mut attempt = Attempt::new("hello there");
        attempt.hand_moved(SECOND);
        attempt.apply(&typing("hello"), 2 * SECOND);
        let tally = attempt.finish().unwrap();
        assert!((tally.words_per_minute() - 60.0).abs() < 0.01);
    }

    #[test]
    fn a_swiped_word_counts_the_time_it_took_to_swipe() {
        let mut attempt = Attempt::new("hello");
        attempt.hand_moved(0);
        attempt.apply(&typing("hello"), 3 * SECOND);
        assert_eq!(attempt.finish().unwrap().words_per_minute(), 20.0);
    }

    #[test]
    fn with_another_keyboard_the_first_letter_only_starts_the_clock() {
        let mut attempt = Attempt::new("abcdef");
        for (i, c) in "abcdef".chars().enumerate() {
            attempt.apply(&typing(&c.to_string()), i as u64 * SECOND);
        }
        let tally = attempt.finish().unwrap();
        assert_eq!((tally.letters, tally.seconds), (5, 5.0));
    }

    #[test]
    fn mistakes_left_and_mistakes_fixed_are_counted_apart() {
        let mut attempt = Attempt::new("the cat");
        attempt.apply(&typing("the dog"), 0);
        attempt.apply(&[TextEdit::Erase(3), TextEdit::Type("cap".into())], SECOND);
        let tally = attempt.finish().unwrap();
        assert_eq!((tally.wrong, tally.erased), (1, 3));
        assert!((tally.left_wrong() - 100.0 / 7.0).abs() < 0.01);
        assert_eq!(tally.fixed(), 30.0);
    }

    #[test]
    fn erasing_an_empty_line_is_not_a_mistake() {
        let mut attempt = Attempt::new("a");
        attempt.apply(&[TextEdit::Erase(4)], 0);
        assert_eq!(attempt.finish(), None);
        attempt.apply(&typing("a"), 0);
        assert_eq!(attempt.finish().unwrap().erased, 0);
    }

    #[test]
    fn capitals_and_a_space_at_the_end_are_forgiven() {
        let mut attempt = Attempt::new("i see");
        attempt.apply(&typing("I see "), 0);
        assert_eq!(attempt.finish().unwrap().wrong, 0);
    }

    #[test]
    fn enter_is_noticed_and_not_typed() {
        let mut attempt = Attempt::new("a");
        assert!(!attempt.apply(&typing("a"), 0));
        assert!(attempt.apply(&[TextEdit::Enter], 1));
        assert_eq!(attempt.typed(), "a");
    }

    #[test]
    fn differences_are_counted_as_in_the_textbook() {
        assert_eq!(edit_distance("kitten", "sitting"), 3);
        assert_eq!(edit_distance("", "abc"), 3);
        assert_eq!(edit_distance("abc", ""), 3);
        assert_eq!(edit_distance("quick brown", "quick brown"), 0);
    }

    #[test]
    fn a_round_weighs_phrases_by_their_time() {
        let mut round = Tally::default();
        round.add(&Tally { phrases: 1, seconds: 10.0, letters: 10, compared: 10, wrong: 1, erased: 0 });
        round.add(&Tally { phrases: 1, seconds: 50.0, letters: 90, compared: 90, wrong: 0, erased: 0 });
        assert_eq!(round.words_per_minute(), 20.0);
        assert_eq!(round.left_wrong(), 1.0);
        assert_eq!(Tally::default().words_per_minute(), 0.0);
    }

    #[test]
    fn the_running_clock_starts_with_the_hand() {
        let mut attempt = Attempt::new("see you");
        assert_eq!(attempt.wanted(), "see you");
        assert_eq!(attempt.running(5 * SECOND), 0.0);
        attempt.hand_moved(2 * SECOND);
        assert_eq!(attempt.running(5 * SECOND), 3.0);
    }

    #[test]
    fn adding_phrases_adds_every_number() {
        let one = Tally { phrases: 1, seconds: 2.0, letters: 3, compared: 4, wrong: 5, erased: 6 };
        let mut sum = one;
        sum.add(&one);
        assert_eq!(sum, Tally { phrases: 2, seconds: 4.0, letters: 6, compared: 8, wrong: 10, erased: 12 });
    }
}
