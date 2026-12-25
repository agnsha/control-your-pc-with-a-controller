//! Whether somebody spoke, and what of the model's words to type.

use model::tuning::hearing as tune;

/// The loudest tenth of a second, 0 to 1. Somebody who says one word after a
/// long pause still counts.
#[must_use]
pub fn loudness(samples: &[f32]) -> f32 {
    samples
        .chunks(tune::PIECE)
        .map(|piece| (piece.iter().map(|s| s * s).sum::<f32>() / piece.len() as f32).sqrt())
        .fold(0.0, f32::max)
}

/// Without the silence before the first sound and after the last one. It
/// takes the model time too, most of all when it makes a recording longer
/// than the 30 seconds the model hears at once.
#[must_use]
pub fn trimmed(samples: &[f32]) -> &[f32] {
    let loud = |piece: &[f32]| loudness(piece) >= tune::QUIET;
    let mut pieces = samples.chunks(tune::PIECE);
    let Some(first) = pieces.position(loud) else { return samples };
    let last = samples.chunks(tune::PIECE).rposition(loud).unwrap_or(first);
    let from = first.saturating_sub(tune::MARGIN_PIECES) * tune::PIECE;
    let to = ((last + 1 + tune::MARGIN_PIECES) * tune::PIECE).min(samples.len());
    samples.get(from..to).unwrap_or(samples)
}

/// What the model says when it was given nothing to hear.
const MADE_UP: [&str; 6] = ["thank you", "thanks for watching", "thank you for watching", "you", "bye", "so"];

/// The words to type, or `None` when there are none. `faint` is for audio
/// that was hardly louder than the room.
#[must_use]
pub fn clean(heard: &str, faint: bool) -> Option<String> {
    // Notes about sounds: "[BLANK_AUDIO]", "[Music]".
    let mut words = String::new();
    let mut inside = 0_u32;
    for letter in heard.chars() {
        match letter {
            '[' => inside += 1,
            ']' => inside = inside.saturating_sub(1),
            '♪' => {}
            _ if inside == 0 => words.push(letter),
            _ => {}
        }
    }
    let words = words.split_whitespace().collect::<Vec<_>>().join(" ");
    // "(music)" or "*sighs*" and nothing else.
    let note = |open, close| words.starts_with(open) && words.ends_with(close);
    let bare = words.trim_matches(|c: char| c.is_ascii_punctuation() || c.is_whitespace()).to_lowercase();
    let nothing = bare.is_empty() || note('(', ')') || note('*', '*');
    (!nothing && !(faint && MADE_UP.contains(&bare.as_str()))).then_some(words)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silence_is_quiet_and_one_word_after_a_pause_is_not() {
        assert!(loudness(&[]) < tune::QUIET);
        assert!(loudness(&[0.001; 32_000]) < tune::QUIET);
        let mut samples = vec![0.0; 160_000];
        samples[150_000..153_200].fill(0.05);
        assert!(loudness(&samples) > tune::FAINT);
    }

    #[test]
    fn silence_at_both_ends_is_cut_off_and_nothing_that_was_said() {
        let mut samples = vec![0.0; 160_000];
        samples[48_000..51_200].fill(0.05);
        samples[80_000..81_600].fill(0.05);
        let margin = tune::MARGIN_PIECES * tune::PIECE;
        assert_eq!(trimmed(&samples), &samples[48_000 - margin..81_600 + margin]);
        assert_eq!(trimmed(&[0.0; 3_000]).len(), 3_000);
        assert_eq!(trimmed(&[0.05; 3_000]).len(), 3_000);
    }

    #[test]
    fn notes_and_made_up_words_are_not_typed() {
        for nothing in ["", "  ", "[BLANK_AUDIO]", " (music)", "*sighs*", "♪♪", " [Music] .", "..."] {
            assert_eq!(clean(nothing, false), None, "{nothing:?}");
        }
        assert_eq!(clean(" Thank you.", true), None);
        assert_eq!(clean(" Thank you.", false).as_deref(), Some("Thank you."));
        assert_eq!(clean(" Thank you for the file.", true).as_deref(), Some("Thank you for the file."));
        assert_eq!(clean(" Hello,\n[noise] world (twice).", false).as_deref(), Some("Hello, world (twice)."));
        assert_eq!(clean(" नमस्ते दुनिया", false).as_deref(), Some("नमस्ते दुनिया"));
    }
}
