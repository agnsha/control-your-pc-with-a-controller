//! Text: from letters to small pictures of them.

use crate::theme::{Type, Weight};
use ab_glyph::{Font, FontRef, Glyph, GlyphId, point};
use std::collections::HashMap;
use std::sync::Arc;

/// A shape as shares of full cover, 0 to 255, with its place.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Mask {
    /// Tells it from all others.
    pub(crate) id: u64,
    pub(crate) left: i32,
    pub(crate) top: i32,
    pub(crate) width: usize,
    pub(crate) cover: Vec<u8>,
    /// Letters get a little thicker when they are dark.
    pub(crate) is_letter: bool,
}

impl Mask {
    pub(crate) const fn height(&self) -> usize {
        match self.cover.len().checked_div(self.width) {
            Some(height) => height,
            None => 0,
        }
    }
}

struct Cut {
    font: FontRef<'static>,
    kern: HashMap<(char, char), f32>,
    units: f32,
}

/// Places within a pixel that letters are drawn for, each way.
const STEPS: f32 = 4.0;
/// Pictures kept at most.
const KEPT: usize = 6_000;

/// The letter, its cut, its size in eighths of a pixel, and its place within
/// a pixel.
type Key = (GlyphId, Weight, u32, u8, u8);

pub(crate) struct Letters {
    cuts: [Cut; 4],
    ready: HashMap<Key, Option<Arc<Mask>>>,
}

impl std::fmt::Debug for Letters {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Letters({} ready)", self.ready.len())
    }
}

fn cut(font: &'static [u8], kern: &'static [u8]) -> Result<Cut, &'static str> {
    let font = FontRef::try_from_slice(font).map_err(|_| "a font is damaged")?;
    let units = font.units_per_em().ok_or("a font has no size")?;
    let kern = kern.as_chunks::<3>().0.iter();
    let kern = kern.map(|[a, b, by]| ((char::from(*a), char::from(*b)), f32::from(*by as i8) / 1000.0));
    Ok(Cut { font, kern: kern.collect(), units })
}

macro_rules! cut {
    ($name:literal) => {
        cut(
            include_bytes!(concat!("../fonts/", $name, ".ttf")),
            include_bytes!(concat!("../fonts/", $name, ".kern")),
        )?
    };
}

impl Letters {
    pub(crate) fn new() -> Result<Self, &'static str> {
        let cuts =
            [cut!("Inter-Regular"), cut!("Inter-Medium"), cut!("Inter-SemiBold"), cut!("InterDisplay-Bold")];
        Ok(Self { cuts, ready: HashMap::new() })
    }

    const fn cut(&self, weight: Weight) -> &Cut {
        let [regular, medium, bold, display] = &self.cuts;
        match weight {
            Weight::Regular => regular,
            Weight::Medium => medium,
            Weight::Bold => bold,
            Weight::Display => display,
        }
    }

    /// Goes through a line, with the place of each letter as a multiple of
    /// the size. Returns its width.
    fn along(&self, text: &str, face: Type, mut each: impl FnMut(GlyphId, f32)) -> f32 {
        let cut = self.cut(face.weight);
        let (mut x, mut before) = (0.0, None);
        for c in text.chars() {
            if let Some(before) = before {
                x += cut.kern.get(&(before, c)).copied().unwrap_or(0.0) + face.track;
            }
            let glyph = cut.font.glyph_id(c);
            each(glyph, x);
            x += cut.font.h_advance_unscaled(glyph) / cut.units;
            before = Some(c);
        }
        x
    }

    /// The width of a line.
    pub(crate) fn width(&self, text: &str, face: Type) -> f32 {
        self.along(text, face, |_, _| {}) * face.size
    }

    /// The pictures of a line that starts at a place in pixels, with letters
    /// of `size` pixels.
    pub(crate) fn line(
        &mut self,
        text: &str,
        face: Type,
        size: f32,
        (left, base): (f32, f32),
        mut put: impl FnMut(Arc<Mask>, i32, i32),
    ) {
        let mut places = Vec::with_capacity(text.len());
        self.along(text, face, |glyph, x| places.push((glyph, x)));
        let split = |v: f32| {
            let steps = (v * STEPS).round();
            let whole = (steps / STEPS).floor();
            (whole as i32, (steps - whole * STEPS) as u8)
        };
        let (y, down) = split(base);
        let eighths = (size * 8.0).round().clamp(8.0, 8.0 * 400.0) as u32;
        for (glyph, x) in places {
            let (x, right) = split(left + x * size);
            if let Some(mask) = self.letter((glyph, face.weight, eighths, right, down)) {
                put(mask, x, y);
            }
        }
    }

    fn letter(&mut self, key: Key) -> Option<Arc<Mask>> {
        if let Some(ready) = self.ready.get(&key) {
            return ready.clone();
        }
        if self.ready.len() >= KEPT {
            self.ready.clear();
        }
        let (id, weight, eighths, right, down) = key;
        let font = &self.cut(weight).font;
        // The size of a font is from its lowest to its highest point.
        let scale = eighths as f32 / 8.0 * font.height_unscaled() / self.cut(weight).units;
        let position = point(f32::from(right) / STEPS, f32::from(down) / STEPS);
        let shape = font.outline_glyph(Glyph { id, scale: scale.into(), position });
        let mask = shape.map(|shape| {
            let bounds = shape.px_bounds();
            let (width, height) = (bounds.width() as usize, bounds.height() as usize);
            let mut cover = vec![0; width * height];
            shape.draw(|x, y, share| {
                if let Some(to) = cover.get_mut(y as usize * width + x as usize) {
                    *to = (share.clamp(0.0, 1.0) * 255.0).round() as u8;
                }
            });
            let whose =
                u64::from(id.0) << 40 | u64::from(eighths) << 8 | u64::from(right) << 4 | u64::from(down);
            let (left, top) = (bounds.min.x as i32, bounds.min.y as i32);
            Arc::new(Mask { id: whose << 2 | weight as u64, left, top, width, cover, is_letter: true })
        });
        self.ready.insert(key, mask.clone());
        mask
    }
}
