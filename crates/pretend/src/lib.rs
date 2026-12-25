//! A pretend player, used only by tests and measurements.
//!
//! It moves the way hands do: smooth strokes that overlap, so corners get
//! rounded, plus missed aim and a small tremble. It is a stand-in until there
//! are recordings from real people, and its numbers are not a promise.

mod pad;

use keys::Key;
use model::Vec2;
pub use pad::PadScript;

/// A repeatable source of chance. The same seed always gives the same player.
#[derive(Clone, Debug)]
pub struct Chance(u64);

impl Chance {
    /// Starts from a seed.
    #[must_use]
    pub const fn new(seed: u64) -> Self {
        Self(seed ^ 0x9E37_79B9_7F4A_7C15)
    }

    /// The next number, as SplitMix64.
    pub const fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Evenly spread from 0 up to 1.
    pub fn unit(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1_u64 << 24) as f32
    }

    /// A whole number below `limit`.
    pub fn below(&mut self, limit: usize) -> usize {
        (self.next() % limit.max(1) as u64) as usize
    }

    /// Bell-shaped, with the given spread.
    pub fn bell(&mut self, spread: f32) -> f32 {
        let radius = (-2.0 * (1.0 - self.unit()).ln()).sqrt();
        radius * (self.unit() * std::f32::consts::TAU).cos() * spread
    }
}

/// How carefully the pretend player moves.
#[derive(Clone, Copy, Debug)]
pub struct Hand {
    /// Key widths by which each letter is missed.
    pub miss: f32,
    /// Share of a stroke that overlaps the next; more rounds the corners.
    pub hurry: f32,
    /// Key widths of tremble.
    pub tremble: f32,
    /// Key widths by which the whole swipe sits off target.
    pub offset: f32,
}

impl Hand {
    /// Slow and exact.
    pub const CAREFUL: Self = Self { miss: 0.18, hurry: 0.2, tremble: 0.02, offset: 0.0 };
    /// An ordinary quick swipe.
    pub const NORMAL: Self = Self { miss: 0.3, hurry: 0.38, tremble: 0.03, offset: 0.0 };
    /// Fast and sloppy.
    pub const HASTY: Self = Self { miss: 0.42, hurry: 0.5, tremble: 0.05, offset: 0.0 };
    /// A thumb on a touchpad it cannot see.
    pub const BLIND: Self = Self { miss: 0.32, hurry: 0.38, tremble: 0.03, offset: 0.6 };
}

/// The keys a word passes through, without repeats next to each other.
#[must_use]
pub fn stops(word: &str) -> Vec<Vec2> {
    let mut found: Vec<Vec2> = Vec::new();
    for c in word.chars() {
        if let Some(key) = Key::for_char(c.to_ascii_lowercase())
            && found.last() != Some(&key.center())
        {
            found.push(key.center());
        }
    }
    found
}

/// Swipes a word: one point for each reading, 4 ms apart.
pub fn swipe(word: &str, hand: Hand, chance: &mut Chance) -> Vec<Vec2> {
    let shift = Vec2::new(chance.bell(hand.offset), chance.bell(hand.offset));
    let aimed: Vec<Vec2> = stops(word)
        .into_iter()
        .map(|p| p + shift + Vec2::new(chance.bell(hand.miss), chance.bell(hand.miss)))
        .collect();
    follow(&aimed, hand, chance)
}

/// Moves through a list of points with smooth, overlapping strokes.
pub fn follow(stops: &[Vec2], hand: Hand, chance: &mut Chance) -> Vec<Vec2> {
    const STEP: f32 = 0.004;
    let Some(first) = stops.first().copied() else { return Vec::new() };
    let mut strokes = Vec::new();
    let mut start = 0.0;
    for pair in stops.windows(2) {
        if let [a, b] = pair {
            // Fitts's law with values typical of thumbs and tilting.
            let lasts = 0.09 + 0.085 * (a.distance(*b) + 1.0).log2();
            strokes.push((start, lasts, *b - *a));
            start += lasts * (1.0 - hand.hurry);
        }
    }
    let end = strokes.last().map_or(0.05, |(s, l, _)| s + l);
    let (phase_x, phase_y) = (chance.unit() * 6.0, chance.unit() * 6.0);
    (0..=(end / STEP) as usize)
        .map(|i| {
            let t = i as f32 * STEP;
            let mut at = first;
            for (start, lasts, by) in &strokes {
                let s = ((t - start) / lasts).clamp(0.0, 1.0);
                // The smoothest way to get from still to still.
                at += *by * (s * s * s * (10.0 - 15.0 * s + 6.0 * s * s));
            }
            let wave = t * 9.0 * std::f32::consts::TAU;
            at + Vec2::new((wave + phase_x).sin(), (wave + phase_y).cos()) * hand.tremble
        })
        .collect()
}
