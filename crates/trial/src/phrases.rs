//! The phrases to copy.
//!
//! They are our own, written in the style of the set used in typing research:
//! short, plain and easy to remember. That set has no licence that would let
//! us ship it, so it is not included.

const TEXT: &str = include_str!("../data/phrases.txt");

/// How many phrases there are.
#[must_use]
pub fn count() -> usize {
    TEXT.lines().count()
}

/// Deals phrases in a mixed order, without repeats until all were used.
#[derive(Clone, Debug)]
pub struct Phrases {
    order: Vec<usize>,
    next: usize,
}

impl Phrases {
    /// The same seed always deals the same order.
    #[must_use]
    pub fn mixed(seed: u64) -> Self {
        let mut order: Vec<usize> = (0..count()).collect();
        let mut state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        for last in (1..order.len()).rev() {
            // Xorshift: plenty for shuffling a few phrases.
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            order.swap(last, (state % (last as u64 + 1)) as usize);
        }
        Self { order, next: 0 }
    }

    /// The next phrase and its number.
    pub fn deal(&mut self) -> (usize, &'static str) {
        let number = self.order.get(self.next % self.order.len().max(1)).copied().unwrap_or(0);
        self.next += 1;
        (number, TEXT.lines().nth(number).unwrap_or(""))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn every_phrase_can_be_typed_with_letters_and_spaces_alone() {
        for phrase in TEXT.lines() {
            assert!(phrase.chars().all(|c| c == ' ' || c.is_ascii_lowercase()), "{phrase}");
            assert!((15..=45).contains(&phrase.len()), "{phrase}");
            assert!(!phrase.contains("  ") && phrase.trim() == phrase);
        }
    }

    #[test]
    fn no_phrase_is_dealt_twice_before_all_were_used() {
        let mut phrases = Phrases::mixed(5);
        let dealt: HashSet<&str> = (0..count()).map(|_| phrases.deal().1).collect();
        assert_eq!(dealt.len(), count());
        assert!(!phrases.deal().1.is_empty());
    }

    #[test]
    fn another_seed_deals_another_order() {
        let first = |seed| {
            let mut p = Phrases::mixed(seed);
            (0..5).map(|_| p.deal().0).collect::<Vec<_>>()
        };
        assert_ne!(first(1), first(2));
        assert_eq!(first(1), first(1));
    }
}
