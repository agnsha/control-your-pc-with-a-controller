//! Finishes, corrects and predicts words typed letter by letter.

use crate::data::WordList;
use crate::{Best, LETTERS, Press};
use keys::{Key, Layer};
use model::tuning::guess as tune;

/// The words to offer, and how likely each letter is to come next.
pub(crate) fn guess(
    list: &WordList,
    previous: Option<&str>,
    presses: &[Press],
) -> (Vec<String>, Option<[f32; LETTERS]>) {
    let before = list.before(previous);
    // Short forms are found without their apostrophe, so it is skipped here.
    let presses: Vec<Press> = presses.iter().copied().filter(|p| p.key.is_letter()).collect();
    let typed: Vec<Key> = presses.iter().map(|p| p.key).collect();
    // One more than offered, in case one of them is what was already typed.
    let mut best = Best::new(tune::OFFERED + 1);
    let mut next = [0.0_f32; LETTERS];
    for (word, letters) in list.by_letters() {
        let (Some(start), Some(rest)) = (letters.get(..typed.len()), letters.get(typed.len()..)) else {
            continue;
        };
        let language = tune::LANGUAGE_WEIGHT * list.cost(before, word);
        if start == typed
            && let Some(place) = rest.first().and_then(|key| next.get_mut(letter_number(*key)))
        {
            *place += (-language).exp();
        }
        let mut cost = language + rest.len() as f32 * tune::MISSING_LETTER_COST;
        for (press, key) in presses.iter().zip(start) {
            cost += press_cost(press, *key);
        }
        best.offer(cost, word);
    }
    let shown: String = typed.iter().map(|k| k.types(Layer::Letters)).collect();
    let mut words = best.spellings(list);
    words.retain(|w| *w != shown);
    words.truncate(tune::OFFERED);
    (words, share_out(next))
}

/// How unlikely it is that this press was meant for `key`.
fn press_cost(press: &Press, key: Key) -> f32 {
    if press.key == key {
        return 0.0;
    }
    let far = press.at.distance(key.center());
    let near = press.at.distance(press.key.center());
    (far * far - near * near).max(0.0) / (2.0 * tune::PRESS_SPREAD * tune::PRESS_SPREAD)
}

fn letter_number(key: Key) -> usize {
    (key.types(Layer::Letters) as usize).wrapping_sub('a' as usize)
}

fn share_out(mut next: [f32; LETTERS]) -> Option<[f32; LETTERS]> {
    let total: f32 = next.iter().sum();
    if total <= 0.0 {
        return None;
    }
    let even = tune::LETTER_FLOOR;
    let scale = (1.0 - even * LETTERS as f32) / total;
    for share in &mut next {
        *share = *share * scale + even;
    }
    Some(next)
}
