use crate::theme::Ink;
use model::Vec2;
use std::collections::HashMap;
use tiny_skia::{
    FillRule, LineCap, LineJoin, Paint, PathBuilder, Pixmap, PremultipliedColorU8, Rect, Stroke, Transform,
};

/// Which cut of the font.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Weight {
    Regular,
    Bold,
}

/// Where text sits against its point.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Align {
    Left,
    Center,
    Right,
}

/// A picture being drawn. Positions are in page units and scaled to pixels.
#[derive(Debug)]
pub struct Canvas {
    pixels: Pixmap,
    scale: f32,
    offset: Vec2,
    fonts: Fonts,
}

struct Fonts {
    regular: fontdue::Font,
    bold: fontdue::Font,
    /// Letters already drawn, by cut, letter and size in quarter pixels.
    ready: HashMap<(Weight, char, u32), Letter>,
}

impl std::fmt::Debug for Fonts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Fonts({} letters ready)", self.ready.len())
    }
}

#[derive(Debug)]
struct Letter {
    left: i32,
    bottom: i32,
    width: usize,
    advance: f32,
    cover: Vec<u8>,
}

/// Drawn letters kept at most. Enough for every size on every page.
const LETTERS_KEPT: usize = 4_000;

impl Canvas {
    /// Prepares the fonts and a small picture.
    ///
    /// # Errors
    /// If a font inside the app is damaged.
    pub fn new() -> Result<Self, &'static str> {
        let load = |bytes: &[u8]| fontdue::Font::from_bytes(bytes, fontdue::FontSettings::default());
        Ok(Self {
            pixels: Pixmap::new(1, 1).ok_or("no memory for the picture")?,
            scale: 1.0,
            offset: Vec2::ZERO,
            fonts: Fonts {
                regular: load(include_bytes!("../fonts/Inter-Regular.otf"))?,
                bold: load(include_bytes!("../fonts/Inter-SemiBold.otf"))?,
                ready: HashMap::new(),
            },
        })
    }

    /// Clears the picture and fits a page of the given size into it.
    /// Returns false when there is nothing to draw on.
    pub(crate) fn begin(&mut self, width: u32, height: u32, page: (f32, f32), background: Ink) -> bool {
        if (self.pixels.width(), self.pixels.height()) != (width, height) {
            let Some(pixels) = Pixmap::new(width, height) else { return false };
            self.pixels = pixels;
        }
        let (w, h) = (width as f32, height as f32);
        self.scale = (w / page.0).min(h / page.1);
        self.offset = Vec2::new((w - page.0 * self.scale) / 2.0, (h - page.1 * self.scale) / 2.0);
        self.pixels.fill(background.color());
        true
    }

    /// The finished picture as `0x00RRGGBB`, row by row.
    pub fn copy_to(&self, target: &mut [u32]) {
        for (to, from) in target.iter_mut().zip(self.pixels.pixels()) {
            *to = u32::from(from.red()) << 16 | u32::from(from.green()) << 8 | u32::from(from.blue());
        }
    }

    /// The finished picture as `0xAARRGGBB`, with the colours multiplied by
    /// how solid they are, which is what see-through windows take.
    pub fn copy_see_through(&self, target: &mut [u32]) {
        for (to, from) in target.iter_mut().zip(self.pixels.pixels()) {
            *to = u32::from_be_bytes([from.alpha(), from.red(), from.green(), from.blue()]);
        }
    }

    /// Width and height in pixels.
    #[must_use]
    pub fn size(&self) -> (u32, u32) {
        (self.pixels.width(), self.pixels.height())
    }

    /// Saves the picture as a PNG, for tests and for looking at pages.
    ///
    /// # Errors
    /// If the picture could not be encoded.
    pub fn png(&self) -> Result<Vec<u8>, String> {
        self.pixels.encode_png().map_err(|e| e.to_string())
    }

    /// Turns a pixel position into page units.
    #[must_use]
    pub fn to_page(&self, x: f32, y: f32) -> Vec2 {
        (Vec2::new(x, y) - self.offset) * (1.0 / self.scale)
    }

    /// Turns page units into a pixel position.
    pub(crate) fn to_pixels(&self, at: Vec2) -> Vec2 {
        at * self.scale + self.offset
    }

    fn placed(&self) -> Transform {
        Transform::from_row(self.scale, 0.0, 0.0, self.scale, self.offset.x, self.offset.y)
    }

    pub(crate) fn rounded(&mut self, at: Vec2, size: Vec2, radius: f32, ink: Ink) {
        if let Some(path) = rounded_path(at, size, radius) {
            self.pixels.fill_path(&path, &paint(ink), FillRule::Winding, self.placed(), None);
        }
    }

    pub(crate) fn outline(&mut self, at: Vec2, size: Vec2, radius: f32, thick: f32, ink: Ink) {
        if let Some(path) = rounded_path(at, size, radius) {
            let stroke = Stroke { width: thick, ..Stroke::default() };
            self.pixels.stroke_path(&path, &paint(ink), &stroke, self.placed(), None);
        }
    }

    pub(crate) fn dot(&mut self, at: Vec2, radius: f32, ink: Ink) {
        if let Some(path) = PathBuilder::from_circle(at.x, at.y, radius) {
            self.pixels.fill_path(&path, &paint(ink), FillRule::Winding, self.placed(), None);
        }
    }

    /// The body of a controller, 320 wide around `middle`.
    pub(crate) fn body(&mut self, middle: Vec2, ink: Ink) {
        let mut path = PathBuilder::new();
        for (i, side) in [1.0, -1.0].into_iter().enumerate() {
            let p = |x: f32, y: f32| (middle.x + side * x, middle.y + y);
            if i == 0 {
                let (x, y) = p(0.0, -74.0);
                path.move_to(x, y);
            }
            let curves = [
                [(40.0, -74.0), (60.0, -80.0), (98.0, -78.0)],
                [(140.0, -76.0), (148.0, -30.0), (158.0, 40.0)],
                [(164.0, 88.0), (140.0, 112.0), (118.0, 96.0)],
                [(98.0, 80.0), (92.0, 58.0), (62.0, 58.0)],
                [(40.0, 58.0), (20.0, 58.0), (0.0, 58.0)],
            ];
            // Down the right side, and up the left one the other way round.
            let points: Vec<_> = curves.into_iter().flatten().collect();
            let mut steps: Vec<(f32, f32)> = std::iter::once((0.0, -74.0)).chain(points).collect();
            if side < 0.0 {
                steps.reverse();
            }
            for [a, b, c] in steps.get(1..).unwrap_or_default().as_chunks::<3>().0 {
                let (a, b, c) = (p(a.0, a.1), p(b.0, b.1), p(c.0, c.1));
                path.cubic_to(a.0, a.1, b.0, b.1, c.0, c.1);
            }
        }
        path.close();
        if let Some(path) = path.finish() {
            self.pixels.fill_path(&path, &paint(ink), FillRule::Winding, self.placed(), None);
        }
    }

    pub(crate) fn ring(&mut self, at: Vec2, radius: f32, thick: f32, ink: Ink) {
        if let Some(path) = PathBuilder::from_circle(at.x, at.y, radius) {
            let stroke = Stroke { width: thick, ..Stroke::default() };
            self.pixels.stroke_path(&path, &paint(ink), &stroke, self.placed(), None);
        }
    }

    pub(crate) fn trail(&mut self, points: impl Iterator<Item = Vec2>, thick: f32, ink: Ink) {
        let mut path = PathBuilder::new();
        for (i, p) in points.enumerate() {
            if i == 0 { path.move_to(p.x, p.y) } else { path.line_to(p.x, p.y) }
        }
        let Some(path) = path.finish() else { return };
        let stroke = Stroke {
            width: thick,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..Stroke::default()
        };
        self.pixels.stroke_path(&path, &paint(ink), &stroke, self.placed(), None);
    }

    /// Writes one line; `at` is on the baseline. Returns its width.
    pub(crate) fn text(
        &mut self,
        text: &str,
        at: Vec2,
        size: f32,
        weight: Weight,
        align: Align,
        ink: Ink,
    ) -> f32 {
        let width = self.text_width(text, size, weight);
        let start = match align {
            Align::Left => 0.0,
            Align::Center => -width / 2.0,
            Align::Right => -width,
        };
        let mut x = (at.x + start) * self.scale + self.offset.x;
        let y = (at.y * self.scale + self.offset.y).round() as i32;
        for c in text.chars() {
            let letter = self.fonts.letter(c, size * self.scale, weight);
            stamp(&mut self.pixels, letter, x.round() as i32, y, ink);
            x += letter.advance;
        }
        width
    }

    pub(crate) fn text_width(&mut self, text: &str, size: f32, weight: Weight) -> f32 {
        let pixels: f32 = text.chars().map(|c| self.fonts.letter(c, size * self.scale, weight).advance).sum();
        pixels / self.scale
    }

    /// Splits text into lines no wider than `width`.
    pub(crate) fn wrap(&mut self, text: &str, width: f32, size: f32, weight: Weight) -> Vec<String> {
        let mut lines = vec![String::new()];
        for word in text.split(' ') {
            let Some(line) = lines.last_mut() else { continue };
            let longer = if line.is_empty() { word.to_owned() } else { format!("{line} {word}") };
            if line.is_empty() || self.text_width(&longer, size, weight) <= width {
                *line = longer;
            } else {
                lines.push(word.to_owned());
            }
        }
        lines
    }
}

impl Fonts {
    fn letter(&mut self, c: char, size: f32, weight: Weight) -> &Letter {
        if self.ready.len() > LETTERS_KEPT {
            self.ready.clear();
        }
        let quarters = (size * 4.0).round().max(4.0) as u32;
        let font = match weight {
            Weight::Regular => &self.regular,
            Weight::Bold => &self.bold,
        };
        self.ready.entry((weight, c, quarters)).or_insert_with(|| {
            let (m, cover) = font.rasterize(c, quarters as f32 / 4.0);
            Letter { left: m.xmin, bottom: m.ymin, width: m.width, advance: m.advance_width, cover }
        })
    }
}

fn paint(ink: Ink) -> Paint<'static> {
    let mut paint = Paint { anti_alias: true, ..Paint::default() };
    paint.set_color(ink.color());
    paint
}

fn rounded_path(at: Vec2, size: Vec2, radius: f32) -> Option<tiny_skia::Path> {
    let rect = Rect::from_xywh(at.x, at.y, size.x, size.y)?;
    let r = radius.min(size.x / 2.0).min(size.y / 2.0);
    let (l, t, right, b) = (rect.left(), rect.top(), rect.right(), rect.bottom());
    let mut p = PathBuilder::new();
    p.move_to(l + r, t);
    p.line_to(right - r, t);
    p.quad_to(right, t, right, t + r);
    p.line_to(right, b - r);
    p.quad_to(right, b, right - r, b);
    p.line_to(l + r, b);
    p.quad_to(l, b, l, b - r);
    p.line_to(l, t + r);
    p.quad_to(l, t, l + r, t);
    p.close();
    p.finish()
}

/// Lays one letter over the picture.
fn stamp(pixels: &mut Pixmap, letter: &Letter, x: i32, y: i32, ink: Ink) {
    if letter.width == 0 {
        return;
    }
    let width = pixels.width() as usize;
    let height = letter.cover.len() / letter.width;
    let top = y - letter.bottom - height as i32;
    for (row, line) in letter.cover.chunks_exact(letter.width).enumerate() {
        let Ok(py) = usize::try_from(top + row as i32) else { continue };
        for (column, cover) in line.iter().enumerate() {
            let Ok(px) = usize::try_from(x + letter.left + column as i32) else { continue };
            if *cover == 0 || px >= width {
                continue;
            }
            if let Some(under) = pixels.pixels_mut().get_mut(py * width + px) {
                *under = blend(*under, ink, *cover);
            }
        }
    }
}

fn blend(under: PremultipliedColorU8, ink: Ink, cover: u8) -> PremultipliedColorU8 {
    let a = u32::from(cover) * u32::from(ink.a) / 255;
    let mix = |over: u8, under: u8| ((u32::from(over) * a + u32::from(under) * (255 - a)) / 255) as u8;
    let alpha = (a + u32::from(under.alpha()) * (255 - a) / 255) as u8;
    let (r, g, b) = (mix(ink.r, under.red()), mix(ink.g, under.green()), mix(ink.b, under.blue()));
    // Colour may never exceed alpha in this format.
    PremultipliedColorU8::from_rgba(r.min(alpha), g.min(alpha), b.min(alpha), alpha).unwrap_or(under)
}
