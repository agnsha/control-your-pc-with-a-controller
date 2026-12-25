//! Where each key of the on-screen keyboard sits, and what it types.
//!
//! Positions are in key widths: `x` runs from 0 on the left edge to
//! [`WIDTH`], `y` from 0 at the top to [`HEIGHT`].

use model::Vec2;

/// Keys on the keyboard.
pub const COUNT: usize = 30;
/// Width of the whole keyboard, in keys.
pub const WIDTH: f32 = 10.75;
/// Height of the whole keyboard, in keys.
pub const HEIGHT: f32 = 3.0;

const COLUMNS: usize = 10;
/// Each half is five keys wide, so its middle key is the third.
const HALF_COLUMNS: usize = 5;
/// How far each row is pushed right, as on a real keyboard.
const ROW_SHIFT: [f32; 3] = [0.0, 0.25, 0.75];
const LETTERS: [&str; 3] = ["qwertyuiop", "asdfghjkl'", "zxcvbnm,.?"];
const SHIFTED: [&str; 3] = ["QWERTYUIOP", "ASDFGHJKL\"", "ZXCVBNM;:!"];
const SYMBOLS: [&str; 3] = ["1234567890", "@#$%&*-+=/", "()[]{}<>_\\"];

/// One key, counted from the top left.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Key(u8);

/// The keys one thumb covers when typing with two sticks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Half {
    /// Q to T and the rows below.
    Left,
    /// Y to P and the rows below.
    Right,
}

/// What the keys type at the moment.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Layer {
    /// Small letters.
    #[default]
    Letters,
    /// Capitals.
    Capitals,
    /// Numbers and symbols.
    Symbols,
}

impl Key {
    /// All keys, row by row.
    pub fn all() -> impl Iterator<Item = Self> {
        (0..COUNT as u8).map(Self)
    }

    /// The key that types this letter or mark without shift.
    #[must_use]
    pub fn for_char(wanted: char) -> Option<Self> {
        Self::all().find(|k| k.types(Layer::Letters) == wanted)
    }

    /// Its place in lists that hold one entry for each key.
    #[must_use]
    pub const fn index(self) -> usize {
        self.0 as usize
    }

    const fn row(self) -> usize {
        self.index() / COLUMNS
    }

    const fn column(self) -> usize {
        self.index() % COLUMNS
    }

    /// The middle of the key.
    #[must_use]
    pub fn center(self) -> Vec2 {
        let shift = ROW_SHIFT.get(self.row()).copied().unwrap_or(0.0);
        Vec2::new(self.column() as f32 + shift + 0.5, self.row() as f32 + 0.5)
    }

    /// Column and row, without the shift of each row. Thumbs on sticks feel
    /// a square grid, not a staggered keyboard.
    #[must_use]
    pub fn on_grid(self) -> Vec2 {
        Vec2::new(self.column() as f32, self.row() as f32)
    }

    /// The key some columns and rows away, stopping at the edges.
    #[must_use]
    pub fn beside(self, columns: i8, rows: i8) -> Self {
        let move_by = |from: usize, by: i8, last: usize| from.saturating_add_signed(by.into()).min(last);
        let row = move_by(self.row(), rows, COUNT / COLUMNS - 1);
        let column = move_by(self.column(), columns, COLUMNS - 1);
        Self((row * COLUMNS + column) as u8)
    }

    /// Which thumb covers it.
    #[must_use]
    pub const fn half(self) -> Half {
        if self.column() < HALF_COLUMNS { Half::Left } else { Half::Right }
    }

    /// The character it types.
    #[must_use]
    pub fn types(self, layer: Layer) -> char {
        let rows = match layer {
            Layer::Letters => LETTERS,
            Layer::Capitals => SHIFTED,
            Layer::Symbols => SYMBOLS,
        };
        rows.get(self.row()).and_then(|r| r.chars().nth(self.column())).unwrap_or(' ')
    }

    /// True for the 26 letters.
    #[must_use]
    pub fn is_letter(self) -> bool {
        self.types(Layer::Letters).is_ascii_alphabetic()
    }
}

/// The key nearest to a point, wherever the point is.
#[must_use]
pub fn nearest(at: Vec2) -> Key {
    Key::all()
        .min_by(|a, b| a.center().distance(at).total_cmp(&b.center().distance(at)))
        .unwrap_or(MIDDLE_LEFT)
}

/// The key nearest to a point of the square grid, on one half only.
#[must_use]
pub fn nearest_on_grid(half: Half, at: Vec2) -> Key {
    Key::all()
        .filter(|k| k.half() == half)
        .min_by(|a, b| a.on_grid().distance(at).total_cmp(&b.on_grid().distance(at)))
        .unwrap_or_else(|| home(half))
}

const MIDDLE_LEFT: Key = Key(12);
const MIDDLE_RIGHT: Key = Key(17);

/// Where a thumb rests when its stick is let go: D on the left, K on the right.
#[must_use]
pub const fn home(half: Half) -> Key {
    match half {
        Half::Left => MIDDLE_LEFT,
        Half::Right => MIDDLE_RIGHT,
    }
}

/// The middle of the whole keyboard.
#[must_use]
pub const fn middle() -> Vec2 {
    Vec2::new(WIDTH / 2.0, HEIGHT / 2.0)
}

/// Keeps a point on the keyboard.
#[must_use]
pub fn keep_inside(at: Vec2) -> Vec2 {
    Vec2::new(at.x.clamp(0.0, WIDTH), at.y.clamp(0.0, HEIGHT))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_letter_and_the_apostrophe_have_a_key() {
        for c in ('a'..='z').chain(['\'']) {
            let key = Key::for_char(c).unwrap();
            assert_eq!(key.types(Layer::Letters), c);
            assert_eq!(nearest(key.center()), key);
        }
    }

    #[test]
    fn no_two_keys_type_the_same_character() {
        let mut seen = std::collections::HashSet::new();
        for key in Key::all() {
            for layer in [Layer::Letters, Layer::Capitals, Layer::Symbols] {
                assert!(seen.insert(key.types(layer)), "{} twice", key.types(layer));
            }
        }
    }

    #[test]
    fn thumbs_rest_on_d_and_k_and_cover_fifteen_keys_each() {
        assert_eq!(home(Half::Left).types(Layer::Letters), 'd');
        assert_eq!(home(Half::Right).types(Layer::Letters), 'k');
        assert_eq!(Key::all().filter(|k| k.half() == Half::Left).count(), 15);
    }

    #[test]
    fn a_half_only_ever_picks_its_own_keys() {
        let far_right = Vec2::new(9.0, 0.0);
        assert_eq!(nearest_on_grid(Half::Left, far_right).types(Layer::Letters), 't');
    }

    #[test]
    fn hopping_stops_at_the_edges() {
        let q = Key::for_char('q').unwrap();
        assert_eq!(q.beside(-1, -1), q);
        assert_eq!(q.beside(1, 1).types(Layer::Letters), 's');
        assert_eq!(q.beside(100, 100).types(Layer::Letters), '?');
    }

    #[test]
    fn every_key_lies_on_the_keyboard() {
        for key in Key::all() {
            assert_eq!(keep_inside(key.center()), key.center());
        }
    }

    #[test]
    fn rows_are_staggered_like_a_real_keyboard() {
        let center = |c| Key::for_char(c).unwrap().center();
        assert_eq!(center('q'), Vec2::new(0.5, 0.5));
        assert_eq!(center('s'), Vec2::new(1.75, 1.5));
        assert_eq!(center('c'), Vec2::new(3.25, 2.5));
        assert_eq!(middle(), Vec2::new(5.375, 1.5));
        assert_eq!(Key::all().filter(|k| k.is_letter()).count(), 26);
    }
}
