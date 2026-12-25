//! What pages draw with: boxes, light, shadows, text and icons, in units that
//! are the same on every screen.

use crate::letters::{Letters, Mask};
use crate::raster::{Corner, Part, Picture, Shape, What, mixed};
use crate::theme::{Ink, Type};
use model::{Area, Vec2};
use std::collections::HashMap;
use std::sync::Arc;
use tiny_skia::{FillRule, LineCap, LineJoin, Path, PathBuilder, Stroke, Transform};

/// Where text sits against its point.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Align {
    Left,
    Center,
    Right,
}

/// How everything inside of something is moved, sized and faded.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Moved {
    pub(crate) by: Vec2,
    pub(crate) zoom: f32,
    /// The place that stays where it is when the size changes.
    pub(crate) about: Vec2,
    /// From 0, not there, to 1.
    pub(crate) fade: f32,
}

impl Default for Moved {
    fn default() -> Self {
        Self { by: Vec2::ZERO, zoom: 1.0, about: Vec2::ZERO, fade: 1.0 }
    }
}

/// Where and how everything is drawn at the moment.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Placed {
    scale: f32,
    offset: Vec2,
    fade: f32,
    clip: Area,
    /// Nothing is on its way, so text can stand on whole pixels.
    still: bool,
}

/// A picture being drawn.
#[derive(Debug)]
pub struct Canvas {
    picture: Picture,
    letters: Letters,
    icons: HashMap<&'static str, &'static str>,
    masks: HashMap<u64, (Arc<Mask>, bool)>,
    shapes: Vec<Shape>,
    placed: Placed,
    changed: Vec<Part>,
}

const ICONS: &str = include_str!("icons.txt");

impl Canvas {
    /// Prepares the fonts and icons.
    ///
    /// # Errors
    /// If a font inside the app is damaged.
    pub fn new() -> Result<Self, &'static str> {
        let nothing = Area::default();
        Ok(Self {
            picture: Picture::default(),
            letters: Letters::new()?,
            icons: ICONS.lines().filter_map(|line| line.split_once(' ')).collect(),
            masks: HashMap::new(),
            shapes: Vec::new(),
            placed: Placed { scale: 1.0, offset: Vec2::ZERO, fade: 1.0, clip: nothing, still: true },
            changed: Vec::new(),
        })
    }

    /// Starts a picture. `scale` is how many pixels one unit has.
    pub(crate) fn begin(&mut self, scale: f32, width: u32, height: u32) {
        self.shapes.clear();
        let clip = Area::new(0.0, 0.0, width as f32, height as f32);
        self.placed = Placed { scale, offset: Vec2::ZERO, fade: 1.0, clip, still: true };
    }

    /// Puts what was drawn since [`Self::begin`] into the picture.
    pub(crate) fn finish(&mut self, back: Ink) {
        let size = self.placed.clip.size();
        self.changed = self.picture.show(size.x as u32, size.y as u32, back, &self.shapes);
        // Drawn shapes that nobody used this time are not kept.
        self.masks.retain(|_, (_, used)| std::mem::take(used));
    }

    /// Width and height in pixels.
    #[must_use]
    pub const fn size(&self) -> (u32, u32) {
        (self.picture.width, self.picture.height)
    }

    /// The picture as `0xAARRGGBB`, with the colours multiplied by how solid
    /// they are, which is what Windows takes.
    #[must_use]
    pub fn pixels(&self) -> &[u32] {
        &self.picture.pixels
    }

    /// Copies what the last picture changed. Returns the rectangles, as left,
    /// top, right and bottom.
    pub fn copy_changes(&self, to: &mut [u32]) -> Vec<[i32; 4]> {
        let width = self.picture.width as usize;
        for part in &self.changed {
            for y in part.top as usize..part.bottom as usize {
                let row = y * width + part.left as usize..y * width + part.right as usize;
                if let (Some(to), Some(from)) = (to.get_mut(row.clone()), self.picture.pixels.get(row)) {
                    to.copy_from_slice(from);
                }
            }
        }
        self.changed.iter().map(|p| [p.left, p.top, p.right, p.bottom]).collect()
    }

    /// Did the last picture change anything?
    #[must_use]
    pub const fn has_changed(&self) -> bool {
        !self.changed.is_empty()
    }

    /// The picture as a PNG, for tests and for looking at pages.
    ///
    /// # Errors
    /// If the picture could not be encoded.
    pub fn png(&self) -> Result<Vec<u8>, String> {
        let bytes = self.pixels().iter().flat_map(|p| {
            let [a, r, g, b] = p.to_be_bytes();
            [r, g, b, a]
        });
        let size = tiny_skia::IntSize::from_wh(self.picture.width, self.picture.height);
        let picture = size.and_then(|size| tiny_skia::Pixmap::from_vec(bytes.collect(), size));
        picture.ok_or("an empty picture")?.encode_png().map_err(|e| e.to_string())
    }

    /// How things are drawn now, to come back to it.
    pub(crate) const fn placed(&self) -> Placed {
        self.placed
    }

    pub(crate) const fn back_to(&mut self, before: Placed) {
        self.placed = before;
    }

    /// Draws what follows moved, sized or faded as one.
    pub(crate) fn go(&mut self, how: Moved) {
        let before = self.placed;
        let still = how.zoom == 1.0 && how.by == Vec2::ZERO;
        self.placed.offset = before.offset + (how.about * (1.0 - how.zoom) + how.by) * before.scale;
        self.placed.scale *= how.zoom;
        self.placed.fade *= how.fade.clamp(0.0, 1.0);
        self.placed.still &= still;
    }

    /// Shows only the part of what follows that is inside a place.
    pub(crate) fn cut(&mut self, area: Area) {
        let area = self.to_pixels_area(area);
        let clip = self.placed.clip;
        self.placed.clip = Area {
            min: Vec2::new(area.min.x.max(clip.min.x), area.min.y.max(clip.min.y)),
            max: Vec2::new(area.max.x.min(clip.max.x), area.max.y.min(clip.max.y)),
        };
    }

    /// Pixels for one unit.
    pub(crate) const fn placed_scale(&self) -> f32 {
        self.placed.scale
    }

    /// Turns a place in pixels into units.
    pub(crate) fn to_units(&self, at: Vec2) -> Vec2 {
        (at - self.placed.offset) * (1.0 / self.placed.scale)
    }

    /// A line around a place that is given in pixels.
    pub(crate) fn edge_in_pixels(&mut self, area: Area, radius: f32, thick: f32, ink: Ink) {
        let corner = Corner::new(radius * self.placed.scale, area);
        self.put(What::Edge { area, corner, thick: thick * self.placed.scale }, ink);
    }

    /// Turns units into a place in pixels.
    pub(crate) fn to_pixels(&self, at: Vec2) -> Vec2 {
        at * self.placed.scale + self.placed.offset
    }

    pub(crate) fn to_pixels_area(&self, area: Area) -> Area {
        Area { min: self.to_pixels(area.min), max: self.to_pixels(area.max) }
    }

    /// What can be seen of a place, in pixels.
    pub(crate) fn seen(&self, area: Area) -> Option<Area> {
        let (area, clip) = (self.to_pixels_area(area), self.placed.clip);
        let min = Vec2::new(area.min.x.max(clip.min.x), area.min.y.max(clip.min.y));
        let max = Vec2::new(area.max.x.min(clip.max.x), area.max.y.min(clip.max.y));
        (max.x - min.x > 4.0 && max.y - min.y > 4.0).then_some(Area { min, max })
    }

    fn put(&mut self, what: What, ink: Ink) {
        let fade = self.placed.fade;
        let what = match what {
            What::Box { area, corner, below } => What::Box { area, corner, below: below.fade(fade) },
            What::Mask { mask, x, y, below } => What::Mask { mask, x, y, below: below.fade(fade) },
            What::Edge { .. } | What::Shadow { .. } | What::Glow { .. } => what,
        };
        let ink = ink.fade(fade);
        let seen = ink.a > 0 || matches!(what, What::Box { below, .. } if below.a > 0);
        let clip = self.placed.clip;
        if seen && clip.max.x > clip.min.x && clip.max.y > clip.min.y {
            self.shapes.push(Shape { what, ink, clip });
        }
    }

    /// Edges of things that do not move stand on whole pixels.
    fn place(&self, area: Area) -> Area {
        let area = self.to_pixels_area(area);
        if !self.placed.still {
            return area;
        }
        let round = |v: Vec2| Vec2::new(v.x.round(), v.y.round());
        Area { min: round(area.min), max: round(area.max) }
    }

    /// A box with round corners.
    pub(crate) fn fill(&mut self, area: Area, radius: f32, ink: Ink) {
        self.fade_down(area, radius, ink, ink);
    }

    /// The same, from one colour at the top to another at the bottom.
    pub(crate) fn fade_down(&mut self, area: Area, radius: f32, top: Ink, below: Ink) {
        let area = self.place(area);
        let corner = Corner::new(radius * self.placed.scale, area);
        self.put(What::Box { area, corner, below }, top);
    }

    /// A box that is not put on whole pixels, for things that slide.
    pub(crate) fn glide(&mut self, area: Area, radius: f32, ink: Ink) {
        let area = self.to_pixels_area(area);
        let corner = Corner::new(radius * self.placed.scale, area);
        self.put(What::Box { area, corner, below: ink }, ink);
    }

    pub(crate) fn dot(&mut self, middle: Vec2, radius: f32, ink: Ink) {
        let by = Vec2::new(radius, radius);
        self.glide(Area { min: middle - by, max: middle + by }, radius, ink);
    }

    /// A line along the inside of a box's edge.
    pub(crate) fn edge(&mut self, area: Area, radius: f32, thick: f32, ink: Ink) {
        let area = self.place(area);
        let corner = Corner::new(radius * self.placed.scale, area);
        self.put(What::Edge { area, corner, thick: (thick * self.placed.scale).max(1.0) }, ink);
    }

    pub(crate) fn ring(&mut self, middle: Vec2, radius: f32, thick: f32, ink: Ink) {
        let by = Vec2::new(radius, radius);
        let area = self.to_pixels_area(Area { min: middle - by, max: middle + by });
        let corner = Corner::new(radius * self.placed.scale, area);
        self.put(What::Edge { area, corner, thick: thick * self.placed.scale }, ink);
    }

    /// Part of a ring, clockwise from the top, with round ends.
    pub(crate) fn arc(&mut self, middle: Vec2, radius: f32, thick: f32, share: f32, ink: Ink) {
        let share = share.clamp(0.0, 1.0);
        if share < 0.004 {
            return;
        }
        // Steps too small to be seen, so that a still one is drawn once.
        let steps = (share * 720.0).round().max(1.0);
        let whose = mixed(name_number("arc"), mixed(u64::from(radius.to_bits()), steps as u64));
        let line = || {
            let mut path = PathBuilder::new();
            for i in 0..=steps as u32 {
                let turn = i as f32 / 720.0 * std::f32::consts::TAU;
                let at = Vec2::new(turn.sin(), -turn.cos()) * (radius - thick / 2.0);
                if i == 0 { path.move_to(at.x, at.y) } else { path.line_to(at.x, at.y) }
            }
            path.finish()
        };
        self.stroke(whose, line, middle, 1.0, thick, ink);
    }

    /// A soft shadow below a box, `soft` units wide and `down` units lower.
    pub(crate) fn shadow(&mut self, area: Area, radius: f32, soft: f32, down: f32, ink: Ink) {
        let by = Vec2::new(0.0, down);
        let area = self.to_pixels_area(Area { min: area.min + by, max: area.max + by });
        let scale = self.placed.scale;
        self.put(What::Shadow { area, radius: radius * scale, soft: soft * scale }, ink);
    }

    /// Light that fades towards the edge of a place.
    pub(crate) fn glow(&mut self, middle: Vec2, size: Vec2, ink: Ink) {
        let area = self.to_pixels_area(Area { min: middle - size * 0.5, max: middle + size * 0.5 });
        self.put(What::Glow { area }, ink);
    }

    /// Writes one line; `at` is on the line that letters stand on. Returns its
    /// width.
    pub(crate) fn text(&mut self, text: &str, at: Vec2, face: Type, align: Align, ink: Ink) -> f32 {
        let width = self.letters.width(text, face);
        let start = match align {
            Align::Left => 0.0,
            Align::Center => -width / 2.0,
            Align::Right => -width,
        };
        let mut place = self.to_pixels(Vec2::new(at.x + start, at.y));
        if self.placed.still {
            place.y = place.y.round();
        }
        let ink = ink.fade(self.placed.fade);
        let clip = self.placed.clip;
        if ink.a > 0 {
            let shapes = &mut self.shapes;
            self.letters.line(text, face, face.size * self.placed.scale, (place.x, place.y), |mask, x, y| {
                shapes.push(Shape { what: What::Mask { mask, x, y, below: ink }, ink, clip });
            });
        }
        width
    }

    /// Writes one line and ends it with dots where there is no more room.
    pub(crate) fn short(
        &mut self,
        text: &str,
        at: Vec2,
        face: Type,
        room: f32,
        align: Align,
        ink: Ink,
    ) -> f32 {
        if self.width(text, face) <= room {
            return self.text(text, at, face, align, ink);
        }
        let mut cut = text.to_owned();
        while cut.pop().is_some() && self.width(&format!("{}…", cut.trim_end()), face) > room {}
        self.text(&format!("{}…", cut.trim_end()), at, face, align, ink)
    }

    pub(crate) fn width(&self, text: &str, face: Type) -> f32 {
        self.letters.width(text, face)
    }

    /// Splits text into lines no wider than `room`.
    pub(crate) fn wrap(&self, text: &str, room: f32, face: Type) -> Vec<String> {
        let mut lines = vec![String::new()];
        for word in text.split(' ') {
            let Some(line) = lines.last_mut() else { continue };
            let longer = if line.is_empty() { word.to_owned() } else { format!("{line} {word}") };
            if line.is_empty() || self.width(&longer, face) <= room {
                *line = longer;
            } else {
                lines.push(word.to_owned());
            }
        }
        lines
    }

    /// Writes several lines. Returns how high they are.
    pub(crate) fn paragraph(
        &mut self,
        text: &str,
        at: Vec2,
        face: Type,
        room: f32,
        align: Align,
        ink: Ink,
    ) -> f32 {
        let high = face.size * 1.45;
        let lines = self.wrap(text, room, face);
        for (i, line) in lines.iter().enumerate() {
            self.text(line, at + Vec2::new(0.0, i as f32 * high), face, align, ink);
        }
        high * lines.len() as f32
    }

    /// An icon by its name, `size` units wide.
    pub(crate) fn icon(&mut self, name: &str, middle: Vec2, size: f32, ink: Ink) {
        self.icon_drawn(name, middle, size, 2.0, ink);
    }

    /// The same with lines of another thickness, on a square of 24.
    pub(crate) fn icon_drawn(&mut self, name: &str, middle: Vec2, size: f32, thick: f32, ink: Ink) {
        let Some(path) = self.icons.get(name).copied() else { return };
        let zoom = size / 24.0;
        let at = middle - Vec2::new(size / 2.0, size / 2.0);
        self.stroke(name_number(name), || path_of(path), at, zoom, thick, ink);
    }

    /// Draws the lines of a shape that was made for a square of its own.
    /// `whose` tells it from other shapes.
    pub(crate) fn stroke(
        &mut self,
        whose: u64,
        path: impl FnOnce() -> Option<Path>,
        at: Vec2,
        zoom: f32,
        thick: f32,
        ink: Ink,
    ) {
        self.path(mixed(whose, u64::from(thick.to_bits())), at, zoom, ink, || {
            let stroke = Stroke {
                width: thick,
                line_cap: LineCap::Round,
                line_join: LineJoin::Round,
                ..Stroke::default()
            };
            path()?.stroke(&stroke, 4.0)
        });
    }

    /// Fills a shape that was made for a square of its own.
    pub(crate) fn path(
        &mut self,
        whose: u64,
        at: Vec2,
        zoom: f32,
        ink: Ink,
        path: impl FnOnce() -> Option<Path>,
    ) {
        self.path_down(whose, at, zoom, (ink, ink), path);
    }

    /// The same, from one colour at the top to another at the bottom.
    pub(crate) fn path_down(
        &mut self,
        whose: u64,
        at: Vec2,
        zoom: f32,
        (ink, below): (Ink, Ink),
        path: impl FnOnce() -> Option<Path>,
    ) {
        if ink.a == 0 || self.placed.fade <= 0.0 {
            return;
        }
        let scale = self.placed.scale * zoom;
        let place = self.to_pixels(at);
        let place = if self.placed.still { Vec2::new(place.x.round(), place.y.round()) } else { place };
        // A quarter of a pixel is as fine as anybody can see.
        let quarters = |v: f32| (v * 4.0).round();
        let (left, top) = ((quarters(place.x) / 4.0).floor(), (quarters(place.y) / 4.0).floor());
        let (right, down) = (quarters(place.x - left) as u64, quarters(place.y - top) as u64);
        let id = mixed(mixed(whose, u64::from((scale * 256.0) as u32)), right << 8 | down);
        let mask = match self.masks.get_mut(&id) {
            Some((mask, used)) => {
                *used = true;
                Some(Arc::clone(mask))
            }
            None => {
                let shift =
                    Transform::from_row(scale, 0.0, 0.0, scale, right as f32 / 4.0, down as f32 / 4.0);
                path()
                    .and_then(|path| path.transform(shift))
                    .and_then(|path| mask_of(id, &path))
                    .map(Arc::new)
            }
        };
        let Some(mask) = mask else { return };
        self.masks.entry(id).or_insert_with(|| (Arc::clone(&mask), true));
        self.put(What::Mask { mask, x: left as i32, y: top as i32, below }, ink);
    }
}

fn mask_of(id: u64, path: &Path) -> Option<Mask> {
    let bounds = path.bounds();
    let (left, top) = (bounds.left().floor() - 1.0, bounds.top().floor() - 1.0);
    let (width, height) = (bounds.right().ceil() - left + 1.0, bounds.bottom().ceil() - top + 1.0);
    let mut mask = tiny_skia::Mask::new(width as u32, height as u32)?;
    mask.fill_path(path, FillRule::Winding, true, Transform::from_translate(-left, -top));
    Some(Mask {
        id,
        left: left as i32,
        top: top as i32,
        width: width as usize,
        cover: mask.data().to_vec(),
        is_letter: false,
    })
}

pub(crate) fn name_number(name: &str) -> u64 {
    name.bytes().fold(11, |all, byte| mixed(all, u64::from(byte)))
}

/// Reads a path of M, L, C, Q and Z with places after each letter.
pub(crate) fn path_of(text: &str) -> Option<Path> {
    let mut path = PathBuilder::new();
    let mut words = text.split(' ').peekable();
    while let Some(word) = words.next() {
        let (letter, first) = word.split_at_checked(1)?;
        let mut numbers = Vec::with_capacity(6);
        if !first.is_empty() {
            numbers.push(first.parse::<f32>().ok()?);
        }
        while let Some(number) = words.peek().and_then(|w| w.parse::<f32>().ok()) {
            numbers.push(number);
            words.next();
        }
        match (letter, numbers.as_slice()) {
            ("M", [x, y]) => path.move_to(*x, *y),
            ("L", [x, y]) => path.line_to(*x, *y),
            ("Q", [a, b, x, y]) => path.quad_to(*a, *b, *x, *y),
            ("C", [a, b, c, d, x, y]) => path.cubic_to(*a, *b, *c, *d, *x, *y),
            ("Z", []) => path.close(),
            _ => return None,
        }
    }
    path.finish()
}
