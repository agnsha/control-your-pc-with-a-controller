//! From a list of shapes to pixels.
//!
//! Only what has changed since the last picture is drawn again, on several
//! threads when it is a lot. So a switch that slides costs a few hundred
//! pixels, and a page that comes in stays smooth on a large screen.

use crate::letters::Mask;
use crate::theme::Ink;
use model::Area;
use std::collections::HashMap;
use std::sync::Arc;

/// One shape, in pixels.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Shape {
    pub(crate) what: What,
    pub(crate) ink: Ink,
    /// Nothing of it is drawn outside of this.
    pub(crate) clip: Area,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum What {
    /// A box with round corners, and the colour at its lower end.
    Box { area: Area, corner: Corner, below: Ink },
    /// A line just inside the edge of a box.
    Edge { area: Area, corner: Corner, thick: f32 },
    /// The shadow of a box. `soft` is how far it fades.
    Shadow { area: Area, radius: f32, soft: f32 },
    /// Light that fades from the middle of a place to its edge.
    Glow { area: Area },
    /// Letters and drawn shapes.
    /// `below` is the colour at the lower end.
    Mask { mask: Arc<Mask>, x: i32, y: i32, below: Ink },
    /// Everything below, blurred, as if seen through frosted glass.
    Frost { area: Area, corner: Corner },
}

/// Round corners. Flat boxes get corners that begin softly instead of a plain
/// quarter of a circle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Corner {
    /// How far the corner reaches along the edges.
    reach: f32,
    power: f32,
}

impl Corner {
    pub(crate) fn new(radius: f32, area: Area) -> Self {
        let size = area.size();
        let room = (size.x.min(size.y) / 2.0).max(0.0);
        let radius = radius.clamp(0.0, room);
        let reach = radius * 1.25;
        if reach <= room { Self { reach, power: 2.6 } } else { Self { reach: radius, power: 2.0 } }
    }

    fn inside(self, by: f32) -> Self {
        Self { reach: (self.reach - by).max(0.0), ..self }
    }

    /// How far a place is outside of the curve, for a place this far from
    /// where the curve is centred.
    fn outside(self, x: f32, y: f32) -> f32 {
        if self.power <= 2.0 {
            return x.hypot(y) - self.reach;
        }
        let reach = self.reach.max(0.001);
        let sum = (x / reach).powf(self.power) + (y / reach).powf(self.power);
        // Far inside or outside, the exact number does not matter.
        if (0.6..1.6).contains(&sum) { (sum.powf(1.0 / self.power) - 1.0) * reach } else { (sum - 1.0) * reach }
    }
}

/// How much of a pixel at `at` lies between two edges.
fn between(at: i32, low: f32, high: f32) -> f32 {
    let at = at as f32;
    ((at + 1.0).min(high) - at.max(low)).clamp(0.0, 1.0)
}

/// How much of a pixel a box covers.
fn cover(x: i32, y: i32, area: &Area, corner: Corner) -> f32 {
    let flat = between(x, area.min.x, area.max.x) * between(y, area.min.y, area.max.y);
    if corner.reach < 0.5 || flat <= 0.0 {
        return flat;
    }
    let (mx, my) = (x as f32 + 0.5, y as f32 + 0.5);
    let dx = (area.min.x + corner.reach - mx).max(mx - (area.max.x - corner.reach));
    let dy = (area.min.y + corner.reach - my).max(my - (area.max.y - corner.reach));
    if dx <= 0.0 || dy <= 0.0 {
        return flat;
    }
    flat.min((0.5 - corner.outside(dx, dy)).clamp(0.0, 1.0))
}

/// Whole pixels. The far edges are not part of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Part {
    pub(crate) left: i32,
    pub(crate) top: i32,
    pub(crate) right: i32,
    pub(crate) bottom: i32,
}

impl Part {
    pub(crate) const fn whole(width: u32, height: u32) -> Self {
        Self { left: 0, top: 0, right: width as i32, bottom: height as i32 }
    }

    fn around(area: &Area) -> Self {
        Self {
            left: area.min.x.floor() as i32,
            top: area.min.y.floor() as i32,
            right: area.max.x.ceil() as i32,
            bottom: area.max.y.ceil() as i32,
        }
    }

    fn within(self, other: Self) -> Self {
        Self {
            left: self.left.max(other.left),
            top: self.top.max(other.top),
            right: self.right.min(other.right),
            bottom: self.bottom.min(other.bottom),
        }
    }

    const fn is_empty(self) -> bool {
        self.right <= self.left || self.bottom <= self.top
    }

    fn with(self, other: Self) -> Self {
        Self {
            left: self.left.min(other.left),
            top: self.top.min(other.top),
            right: self.right.max(other.right),
            bottom: self.bottom.max(other.bottom),
        }
    }

    const fn pixels(self) -> i64 {
        if self.is_empty() { 0 } else { (self.right - self.left) as i64 * (self.bottom - self.top) as i64 }
    }
}

/// A colour multiplied by how solid it is, `0xAARRGGBB`, `share` of it.
fn premultiplied(ink: Ink, share: f32) -> u32 {
    let a = f32::from(ink.a) * share;
    let part = |c: u8| (f32::from(c) * a / 255.0 + 0.5) as u32;
    ((a + 0.5) as u32) << 24 | part(ink.r) << 16 | part(ink.g) << 8 | part(ink.b)
}

/// Lays a colour over a pixel. Two parts at a time.
#[inline]
const fn over(under: u32, ink: u32) -> u32 {
    let rest = 255 - (ink >> 24);
    let odd = (under & 0x00FF_00FF) * rest + 0x0080_0080;
    let odd = ((odd + ((odd >> 8) & 0x00FF_00FF)) >> 8) & 0x00FF_00FF;
    let even = ((under >> 8) & 0x00FF_00FF) * rest + 0x0080_0080;
    let even = (even + ((even >> 8) & 0x00FF_00FF)) & 0xFF00_FF00;
    ink + (odd | even)
}

/// The same colour, `share` of 255 of it.
#[inline]
const fn thinner(ink: u32, share: u32) -> u32 {
    let odd = (ink & 0x00FF_00FF) * share + 0x0080_0080;
    let odd = ((odd + ((odd >> 8) & 0x00FF_00FF)) >> 8) & 0x00FF_00FF;
    let even = ((ink >> 8) & 0x00FF_00FF) * share + 0x0080_0080;
    let even = (even + ((even >> 8) & 0x00FF_00FF)) & 0xFF00_FF00;
    odd | even
}

/// Some rows of a picture.
struct Rows<'a> {
    pixels: &'a mut [u32],
    width: usize,
    /// The part of the picture that may be drawn on.
    part: Part,
    /// The first row in `pixels`.
    first: i32,
}

impl Rows<'_> {
    fn row(&mut self, y: i32, left: i32, right: i32) -> &mut [u32] {
        let start = (y - self.first) as usize * self.width;
        self.pixels.get_mut(start + left as usize..start + right.max(left) as usize).unwrap_or_default()
    }

    fn draw(&mut self, shape: &Shape, frost: Option<&Frosted>) {
        let part = Part::around(&shape.clip).within(self.part);
        let ink = shape.ink;
        match &shape.what {
            What::Box { area, corner, below } => {
                let inside = part.within(Part::around(area));
                let high = area.size().y.max(1.0);
                for y in inside.top..inside.bottom {
                    let ink = if *below == ink {
                        ink
                    } else {
                        ink.mix(*below, (y as f32 + 0.5 - area.min.y) / high)
                    };
                    self.solid_row(y, inside, area, *corner, ink);
                }
            }
            What::Edge { area, corner, thick } => self.edge(part, area, *corner, *thick, ink),
            What::Shadow { area, radius, soft } => self.shadow(part, area, *radius, *soft, ink),
            What::Glow { area } => self.glow(part, area, ink),
            What::Mask { mask, x, y, below } => {
                self.mask(part, mask, x + mask.left, y + mask.top, (ink, *below));
            }
            What::Frost { area, corner } => {
                let Some(frost) = frost else { return };
                let inside = part.within(Part::around(area));
                for y in inside.top..inside.bottom {
                    for (x, to) in (inside.left..).zip(self.row(y, inside.left, inside.right)) {
                        let share = cover(x, y, area, *corner);
                        if share > 0.0 {
                            let seen = frost.at(x, y);
                            *to = over(*to, thinner(seen, (share * 255.0 + 0.5) as u32));
                        }
                    }
                }
            }
        }
    }

    /// One row of a box: its ends pixel by pixel, the rest at once.
    fn solid_row(&mut self, y: i32, inside: Part, area: &Area, corner: Corner, ink: Ink) {
        let my = y as f32 + 0.5;
        let round = my < area.min.y + corner.reach || my > area.max.y - corner.reach;
        let ends = if round { corner.reach } else { 0.0 };
        let from = ((area.min.x + ends).ceil() as i32).clamp(inside.left, inside.right);
        let to = ((area.max.x - ends).floor() as i32).clamp(from, inside.right);
        let row = self.row(y, inside.left, inside.right);
        let (mut slow, mut fast) = (premultiplied(ink, 1.0), premultiplied(ink, between(y, area.min.y, area.max.y)));
        if ink.a == 0 {
            (slow, fast) = (0, 0);
        }
        for (x, pixel) in (inside.left..).zip(row.iter_mut()) {
            if x >= from && x < to {
                continue;
            }
            let share = cover(x, y, area, corner);
            if share > 0.0 {
                *pixel = over(*pixel, thinner(slow, (share * 255.0 + 0.5) as u32));
            }
        }
        let middle = row.get_mut((from - inside.left) as usize..(to - inside.left) as usize).unwrap_or_default();
        if fast >> 24 == 255 {
            middle.fill(fast);
        } else {
            middle.iter_mut().for_each(|pixel| *pixel = over(*pixel, fast));
        }
    }

    fn edge(&mut self, part: Part, area: &Area, corner: Corner, thick: f32, ink: Ink) {
        let by = model::Vec2::new(thick, thick);
        let hole = Area { min: area.min + by, max: area.max - by };
        let (inner, solid) = (corner.inside(thick), premultiplied(ink, 1.0));
        let inside = part.within(Part::around(area));
        let deep = corner.reach.max(thick) + 1.0;
        for y in inside.top..inside.bottom {
            let my = y as f32 + 0.5;
            let whole = my < area.min.y + deep || my > area.max.y - deep;
            let skip_from = (area.min.x + deep).ceil() as i32;
            let skip_to = (area.max.x - deep).floor() as i32;
            // Between the corners, a row away from the ends has two pixels.
            let in_line = my > area.min.y + thick + 1.0 && my < area.max.y - thick - 1.0;
            for (x, pixel) in (inside.left..).zip(self.row(y, inside.left, inside.right)) {
                if in_line && x >= skip_from && x < skip_to || !whole && x >= skip_from && x < skip_to {
                    continue;
                }
                let share = cover(x, y, area, corner) - cover(x, y, &hole, inner);
                if share > 0.0 {
                    *pixel = over(*pixel, thinner(solid, (share * 255.0 + 0.5) as u32));
                }
            }
        }
    }

    fn shadow(&mut self, part: Part, area: &Area, radius: f32, soft: f32, ink: Ink) {
        let soft = soft.max(0.5);
        let grow = model::Vec2::new(soft, soft);
        let inside = part.within(Part::around(&Area { min: area.min - grow, max: area.max + grow }));
        let solid = premultiplied(ink, 1.0);
        // From `soft` inside the edge to `soft` outside of it.
        let fades: [u32; 65] = std::array::from_fn(|i| {
            let t = 1.0 - i as f32 / 64.0;
            (t * t * (3.0 - 2.0 * t) * 255.0) as u32
        });
        let middle = area.middle();
        let half = area.size() * 0.5;
        // A soft edge has no sharp corners.
        let radius = (radius + soft * 0.6).min(half.x).min(half.y).max(0.0);
        let (bx, by) = (half.x - radius, half.y - radius);
        for y in inside.top..inside.bottom {
            let qy = (y as f32 + 0.5 - middle.y).abs() - by;
            for (x, pixel) in (inside.left..).zip(self.row(y, inside.left, inside.right)) {
                let qx = (x as f32 + 0.5 - middle.x).abs() - bx;
                let out = if qx > 0.0 && qy > 0.0 { (qx * qx + qy * qy).sqrt() } else { qx.max(qy) } - radius;
                let step = ((out / soft + 1.0) * 32.0) as usize;
                let share = if out < -soft { 255 } else { fades.get(step).copied().unwrap_or(0) };
                if share > 0 {
                    *pixel = over(*pixel, thinner(solid, share));
                }
            }
        }
    }

    fn glow(&mut self, part: Part, area: &Area, ink: Ink) {
        let (middle, half, solid) = (area.middle(), area.size() * 0.5, premultiplied(ink, 1.0));
        let inside = part.within(Part::around(area));
        for y in inside.top..inside.bottom {
            let dy = (y as f32 + 0.5 - middle.y) / half.y;
            for (x, pixel) in (inside.left..).zip(self.row(y, inside.left, inside.right)) {
                let dx = (x as f32 + 0.5 - middle.x) / half.x;
                let rest = 1.0 - dx * dx - dy * dy;
                if rest > 0.0 {
                    // A little noise, so that slow fades show no steps.
                    let noise = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77);
                    let share = rest * rest * 255.0 + (noise >> 24) as f32 / 512.0;
                    *pixel = over(*pixel, thinner(solid, (share as u32).min(255)));
                }
            }
        }
    }

    fn mask(&mut self, part: Part, mask: &Mask, left: i32, top: i32, (ink, below): (Ink, Ink)) {
        if mask.width == 0 {
            return;
        }
        let whole =
            Part { left, top, right: left + mask.width as i32, bottom: top + mask.height() as i32 };
        let inside = part.within(whole);
        if inside.is_empty() {
            return;
        }
        let solid = premultiplied(ink, 1.0);
        let dark = ink.is_dark() && mask.is_letter;
        let high = mask.height() as f32;
        for y in inside.top..inside.bottom {
            let solid = if ink == below {
                solid
            } else {
                premultiplied(ink.mix(below, ((y - top) as f32 + 0.5) / high), 1.0)
            };
            let start = (y - top) as usize * mask.width + (inside.left - left) as usize;
            let shares = mask.cover.get(start..).unwrap_or_default();
            for (pixel, share) in self.row(y, inside.left, inside.right).iter_mut().zip(shares) {
                let share = u32::from(*share);
                if share > 0 {
                    // Dark on light looks thinner than light on dark.
                    let share = if dark { share + share * (255 - share) / 900 } else { share };
                    *pixel = over(*pixel, thinner(solid, share));
                }
            }
        }
    }
}

/// How much smaller the blurred picture is.
const SMALLER: usize = 4;

/// A blurred picture of everything below a sheet of frosted glass.
#[derive(Debug)]
struct Frosted {
    of: u64,
    width: usize,
    height: usize,
    pixels: Vec<u32>,
}

impl Frosted {
    fn new(of: u64, whole: &[u32], width: usize) -> Self {
        let height = whole.len() / width.max(1);
        let (small, low) = (width.div_ceil(SMALLER).max(1), height.div_ceil(SMALLER).max(1));
        let mut parts = vec![[0_f32; 4]; small * low];
        for (row, to) in parts.chunks_exact_mut(small).enumerate() {
            for (column, to) in to.iter_mut().enumerate() {
                let mut count = 0.0;
                for y in (row * SMALLER..(row + 1) * SMALLER).step_by(2).filter(|y| *y < height) {
                    for x in (column * SMALLER..(column + 1) * SMALLER).step_by(2).filter(|x| *x < width) {
                        let from = whole.get(y * width + x).copied().unwrap_or(0).to_be_bytes();
                        to.iter_mut().zip(from).for_each(|(to, from)| *to += f32::from(from));
                        count += 1.0;
                    }
                }
                to.iter_mut().for_each(|v| *v /= f32::max(count, 1.0));
            }
        }
        // Three plain means one after the other are nearly a bell curve.
        for _ in 0..3 {
            parts = mean_along(&parts, small, low);
            parts = mean_along(&parts, low, small);
        }
        let pixels = parts.iter().map(|p| u32::from_be_bytes(p.map(|v| (v + 0.5) as u8))).collect();
        Self { of, width: small, height: low, pixels }
    }

    fn at(&self, x: i32, y: i32) -> u32 {
        let place = |v: i32, most: usize| {
            let v = ((v as f32 + 0.5) / SMALLER as f32 - 0.5).max(0.0);
            let low = (v as usize).min(most.saturating_sub(1));
            (low, (low + 1).min(most.saturating_sub(1)), ((v - low as f32).clamp(0.0, 1.0) * 255.0) as u32)
        };
        let ((x0, x1, tx), (y0, y1, ty)) = (place(x, self.width), place(y, self.height));
        let get = |x: usize, y: usize| self.pixels.get(y * self.width + x).copied().unwrap_or(0);
        let mix = |a: u32, b: u32, t: u32| thinner(a, 255 - t) + thinner(b, t);
        mix(mix(get(x0, y0), get(x1, y0), tx), mix(get(x0, y1), get(x1, y1), tx), ty)
    }
}

/// The mean over a few neighbours in each row, with rows and columns swapped
/// in the answer.
fn mean_along(from: &[[f32; 4]], width: usize, height: usize) -> Vec<[f32; 4]> {
    const REACH: usize = 5;
    let mut to = vec![[0.0; 4]; from.len()];
    for (y, row) in from.chunks_exact(width).enumerate() {
        let at = |x: isize| row.get(x.clamp(0, width as isize - 1) as usize).copied().unwrap_or_default();
        let mut sum = [0.0; 4];
        for x in -(REACH as isize)..=REACH as isize {
            sum.iter_mut().zip(at(x)).for_each(|(s, v)| *s += v);
        }
        for x in 0..width {
            if let Some(to) = to.get_mut(x * height + y) {
                *to = sum.map(|v| v / (2 * REACH + 1) as f32);
            }
            let (new, old) = (at((x + REACH + 1) as isize), at(x as isize - REACH as isize));
            sum.iter_mut().zip(new).zip(old).for_each(|((s, new), old)| *s += new - old);
        }
    }
    to
}

/// A picture, and what is on it.
#[derive(Debug, Default)]
pub(crate) struct Picture {
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) pixels: Vec<u32>,
    back: u32,
    /// Every shape that is on it, by its number, with how often and where.
    on_it: HashMap<u64, (u32, Part)>,
    frosted: Option<Frosted>,
}

/// More pixels than this are shared between threads.
const ENOUGH_TO_SHARE: i64 = 150_000;
/// Parts that are drawn again one by one. More are put together.
const PARTS: usize = 12;

impl Picture {
    /// Changes the picture so that it shows these shapes. Returns the parts
    /// that are different now.
    pub(crate) fn show(&mut self, width: u32, height: u32, back: Ink, shapes: &[Shape]) -> Vec<Part> {
        let whole = Part::whole(width, height);
        let back = premultiplied(back, 1.0);
        let anew = (self.width, self.height, self.back) != (width, height, back) || self.pixels.is_empty();
        let numbers: Vec<u64> = shapes.iter().map(number).collect();
        let frost = shapes.iter().position(|s| matches!(s.what, What::Frost { .. }));
        let mut now: HashMap<u64, (u32, Part)> = HashMap::with_capacity(shapes.len());
        for (shape, number) in shapes.iter().zip(&numbers) {
            now.entry(*number).or_insert_with(|| (0, bounds(shape).within(whole))).0 += 1;
        }
        let mut changed = Vec::new();
        if anew {
            (self.width, self.height, self.back) = (width, height, back);
            self.pixels = vec![back; width as usize * height as usize];
            changed.push(whole);
        } else {
            let times = |all: &HashMap<u64, (u32, Part)>, number| all.get(number).map_or(0, |(times, _)| *times);
            for (number, (count, part)) in now.iter().chain(&self.on_it) {
                if times(&now, number) != times(&self.on_it, number) || *count == 0 {
                    add(&mut changed, *part);
                }
            }
        }
        if let Some(at) = frost {
            let of = numbers.iter().take(at).fold(1, |all, n| mixed(all, *n));
            if self.frosted.as_ref().is_none_or(|f| f.of != of) {
                let mut below = vec![back; self.pixels.len()];
                draw_part(&mut below, width, whole, back, shapes.get(..at).unwrap_or_default(), None);
                self.frosted = Some(Frosted::new(of, &below, width as usize));
                for shape in shapes.iter().filter(|s| matches!(s.what, What::Frost { .. })) {
                    add(&mut changed, bounds(shape).within(whole));
                }
            }
        }
        changed.retain(|part| !part.is_empty());
        for part in &changed {
            draw_part(&mut self.pixels, width, *part, back, shapes, self.frosted.as_ref());
        }
        self.on_it = now;
        changed
    }
}

/// Adds a part, and puts parts together where that saves drawing twice.
fn add(all: &mut Vec<Part>, mut part: Part) {
    if part.is_empty() {
        return;
    }
    while let Some(at) = all.iter().position(|other| {
        let both = other.with(part).pixels();
        both <= (other.pixels() + part.pixels()) * 5 / 4
    }) {
        part = part.with(all.swap_remove(at));
    }
    all.push(part);
    if all.len() > PARTS
        && let Some(both) = all.iter().copied().reduce(Part::with)
    {
        *all = vec![both];
    }
}

fn draw_part(pixels: &mut [u32], width: u32, part: Part, back: u32, shapes: &[Shape], frost: Option<&Frosted>) {
    let row = width as usize;
    let start = part.top as usize * row;
    let end = part.bottom as usize * row;
    let Some(pixels) = pixels.get_mut(start..end) else { return };
    let near: Vec<&Shape> = shapes.iter().filter(|s| !bounds(s).within(part).is_empty()).collect();
    let near = &near;
    let work = move |pixels: &mut [u32], first: i32| {
        let rows = (pixels.len() / row.max(1)) as i32;
        let part = Part { top: first, bottom: first + rows, ..part };
        let mut some = Rows { pixels, width: row, part, first };
        for y in part.top..part.bottom {
            some.row(y, part.left, part.right).fill(back);
        }
        near.iter().for_each(|shape| some.draw(shape, frost));
    };
    let threads = if part.pixels() > ENOUGH_TO_SHARE {
        std::thread::available_parallelism().map_or(1, usize::from).clamp(1, 4)
    } else {
        1
    };
    if threads == 1 {
        return work(pixels, part.top);
    }
    // Twice as many pieces as threads, because some rows take longer.
    let rows = (part.bottom - part.top) as usize;
    let each = rows.div_ceil(threads * 2).max(1);
    let mut lanes: Vec<Vec<(i32, &mut [u32])>> = (0..threads).map(|_| Vec::new()).collect();
    for (i, piece) in pixels.chunks_mut(each * row).enumerate() {
        if let Some(lane) = lanes.get_mut(i % threads) {
            lane.push((part.top + (i * each) as i32, piece));
        }
    }
    std::thread::scope(|scope| {
        for lane in lanes {
            scope.spawn(move || lane.into_iter().for_each(|(first, piece)| work(piece, first)));
        }
    });
}

/// Everything that a shape can touch.
fn bounds(shape: &Shape) -> Part {
    let part = match &shape.what {
        What::Box { area, .. } | What::Edge { area, .. } | What::Glow { area } | What::Frost { area, .. } => {
            Part::around(area)
        }
        What::Shadow { area, soft, .. } => {
            let grow = model::Vec2::new(*soft, *soft);
            Part::around(&Area { min: area.min - grow, max: area.max + grow })
        }
        What::Mask { mask, x, y, .. } => {
            let (left, top) = (x + mask.left, y + mask.top);
            Part { left, top, right: left + mask.width as i32, bottom: top + mask.height() as i32 }
        }
    };
    part.within(Part::around(&shape.clip))
}

pub(crate) const fn mixed(all: u64, next: u64) -> u64 {
    let x = (all.rotate_left(23) ^ next).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    x ^ (x >> 29)
}

/// A number that only an equal shape has, as good as certain.
fn number(shape: &Shape) -> u64 {
    let ink = |i: Ink| u64::from(u32::from_be_bytes([i.a, i.r, i.g, i.b]));
    let place = |all, a: &Area| {
        [a.min.x, a.min.y, a.max.x, a.max.y].into_iter().fold(all, |all, v| mixed(all, u64::from(v.to_bits())))
    };
    let float = |all, v: f32| mixed(all, u64::from(v.to_bits()));
    let corner = |all, c: &Corner| float(float(all, c.reach), c.power);
    let all = place(mixed(7, ink(shape.ink)), &shape.clip);
    match &shape.what {
        What::Box { area, corner: c, below } => corner(place(mixed(all, 1 + ink(*below) * 8), area), c),
        What::Edge { area, corner: c, thick } => corner(float(place(mixed(all, 2), area), *thick), c),
        What::Shadow { area, radius, soft } => float(float(place(mixed(all, 3), area), *radius), *soft),
        What::Glow { area } => place(mixed(all, 4), area),
        What::Mask { mask, x, y, below } => {
            mixed(mixed(mixed(all, 5 + ink(*below) * 8), mask.id), u64::from(*x as u32) << 32 | u64::from(*y as u32))
        }
        What::Frost { area, corner: c } => corner(place(mixed(all, 6), area), c),
    }
}
