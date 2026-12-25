//! Reads a swipe as a word.
//!
//! Every likely word is laid over the swipe: its letters are matched, in
//! order, to points along the path, and the cheapest matching wins. A letter
//! costs more the further the path stays from its key, and the path between
//! two letters costs more the further it strays from the straight line. That
//! forgives rounded corners, which comparing whole shapes does not.

use crate::Best;
use crate::data::WordList;
use keys::Key;
use model::Vec2;
use model::tuning::guess as tune;

const NEVER: f32 = f32::INFINITY;

pub(crate) fn guess(list: &WordList, previous: Option<&str>, path: &[Vec2], blind: bool) -> Vec<String> {
    let Some(path) = Path::even_out(path) else { return Vec::new() };
    let before = list.before(previous);
    let reach = if blind { tune::SWIPE_END_REACH_BLIND } else { tune::SWIPE_END_REACH };
    let mut best = Best::new(if blind { tune::BLIND_SHORTLIST } else { tune::OFFERED });
    let mut costs = Costs::new(&path.points);
    for (word, stops) in list.by_stops() {
        let (Some(first), Some(last)) = (stops.first(), stops.last()) else { continue };
        if stops.len() < 2
            || first.center().distance(path.start) > reach
            || last.center().distance(path.end) > reach
        {
            continue;
        }
        let known = path.length_cost(stops) + tune::LANGUAGE_WEIGHT * list.cost(before, word);
        if known < best.limit() {
            best.offer(known + costs.along(stops, best.limit() - known), word);
        }
    }
    if !blind {
        return best.spellings(list);
    }

    // Second look: move the whole swipe to where each word would want it.
    let mut placed = Best::new(tune::OFFERED);
    for (_, word) in &best.found {
        let stops = list.stops(*word);
        let shift = path.likely_shift(stops);
        let moved: Vec<Vec2> = path.points.iter().map(|p| *p + shift).collect();
        let far = shift.length() / tune::BLIND_OFFSET_SPREAD;
        let known = path.length_cost(stops)
            + tune::LANGUAGE_WEIGHT * list.cost(before, *word)
            + far * far / 2.0;
        placed.offer(known + Costs::new(&moved).along(stops, NEVER), *word);
    }
    placed.spellings(list)
}

/// A swipe with its points evened out, so a pause adds no weight.
struct Path {
    points: Vec<Vec2>,
    length: f32,
    start: Vec2,
    end: Vec2,
}

impl Path {
    fn even_out(raw: &[Vec2]) -> Option<Self> {
        let clean: Vec<Vec2> = raw.iter().copied().filter(|p| p.is_finite()).collect();
        let (start, end) = (*clean.first()?, *clean.last()?);
        let length: f32 = clean.windows(2).map(|w| gap(w)).sum();
        if length < tune::SWIPE_SPACING {
            return None;
        }
        let most = (tune::SWIPE_MAX_POINTS - 2) as f32;
        let spacing = tune::SWIPE_SPACING.max(length / most);
        let mut points = vec![start];
        let mut since = 0.0;
        for pair in clean.windows(2) {
            let [a, b] = pair else { continue };
            let step = a.distance(*b);
            let mut along = spacing - since;
            while along <= step {
                points.push(a.lerp(*b, along / step));
                along += spacing;
            }
            since = step - (along - spacing);
        }
        points.push(end);
        Some(Self { points, length, start, end })
    }

    fn length_cost(&self, stops: &[Key]) -> f32 {
        let wanted: f32 = stops
            .windows(2)
            .map(|w| if let [a, b] = w { a.center().distance(b.center()) } else { 0.0 })
            .sum();
        // One key of slack keeps short words from being judged too harshly.
        let ratio = ((self.length + 1.0) / (wanted + 1.0)).ln() / tune::SWIPE_LENGTH_SPREAD;
        ratio * ratio / 2.0
    }

    /// How far to move the swipe so that it sits best on the word.
    fn likely_shift(&self, stops: &[Key]) -> Vec2 {
        let (Some(first), Some(last)) = (stops.first(), stops.last()) else { return Vec2::ZERO };
        let ends = (first.center() - self.start) + (last.center() - self.end);
        let middles = (middle_of_word(stops) - middle_of(&self.points)) * 2.0;
        let measured = (ends + middles) * 0.25;
        // Three rough measurements against how far off swipes usually are.
        let sure = tune::BLIND_OFFSET_SPREAD.powi(2);
        let unsure = tune::SWIPE_LETTER_SPREAD.powi(2) / 3.0;
        measured * (sure / (sure + unsure))
    }
}

fn gap(pair: &[Vec2]) -> f32 {
    if let [a, b] = pair { a.distance(*b) } else { 0.0 }
}

fn middle_of(points: &[Vec2]) -> Vec2 {
    let sum = points.iter().fold(Vec2::ZERO, |sum, p| sum + *p);
    sum * (1.0 / points.len().max(1) as f32)
}

/// The middle of the ideal path through a word, weighted by length.
fn middle_of_word(stops: &[Key]) -> Vec2 {
    let mut sum = Vec2::ZERO;
    let mut total = 0.0;
    for pair in stops.windows(2) {
        let [a, b] = pair else { continue };
        let (a, b) = (a.center(), b.center());
        let weight = a.distance(b);
        sum += a.lerp(b, 0.5) * weight;
        total += weight;
    }
    if total > 0.0 { sum * (1.0 / total) } else { Vec2::ZERO }
}

/// Costs of matching this swipe to keys and to lines between keys.
/// Lines are worked out the first time a word needs them.
struct Costs<'a> {
    points: &'a [Vec2],
    letters: Vec<Vec<f32>>,
    /// Running totals along the swipe, one list for each pair of keys.
    lines: Vec<Option<Box<[f32]>>>,
    now: Vec<f32>,
    next: Vec<f32>,
}

impl<'a> Costs<'a> {
    fn new(points: &'a [Vec2]) -> Self {
        let letters = Key::all()
            .map(|key| {
                points.iter().map(|p| squared(key.center().distance(*p), tune::SWIPE_LETTER_SPREAD)).collect()
            })
            .collect();
        Self {
            points,
            letters,
            lines: vec![None; keys::COUNT * keys::COUNT],
            now: vec![NEVER; points.len()],
            next: vec![NEVER; points.len()],
        }
    }

    /// The cheapest way to match the word, or a large number once it is
    /// certain to cost more than `limit`.
    fn along(&mut self, stops: &[Key], limit: f32) -> f32 {
        let Some(first) = stops.first() else { return NEVER };
        self.now.fill(NEVER);
        let at_start = self.letters.get(first.index()).and_then(|l| l.first()).copied();
        if let (Some(place), Some(cost)) = (self.now.first_mut(), at_start) {
            *place = cost;
        }
        for pair in stops.windows(2) {
            let [from, to] = pair else { continue };
            let points = self.points;
            let line = self
                .lines
                .get_mut(from.index() * keys::COUNT + to.index())
                .map(|slot| &**slot.get_or_insert_with(|| line_totals(points, *from, *to)));
            let (Some(line), Some(letter)) = (line, self.letters.get(to.index())) else { return NEVER };
            // Cheapest place to have left the last letter, seen so far.
            let mut left = NEVER;
            let mut cheapest = NEVER;
            for (((now, next), total), here) in
                self.now.iter().zip(self.next.iter_mut()).zip(line).zip(letter)
            {
                left = left.min(now - total);
                *next = left + total + here;
                cheapest = cheapest.min(*next);
            }
            if cheapest > limit {
                return NEVER;
            }
            std::mem::swap(&mut self.now, &mut self.next);
        }
        self.now.last().copied().unwrap_or(NEVER)
    }
}

fn line_totals(points: &[Vec2], from: Key, to: Key) -> Box<[f32]> {
    let (a, b) = (from.center(), to.center());
    let mut total = 0.0;
    points
        .iter()
        .map(|p| {
            total += tune::SWIPE_LINE_WEIGHT * squared(p.distance_to_line(a, b), tune::SWIPE_LINE_SPREAD);
            total
        })
        .collect()
}

fn squared(distance: f32, spread: f32) -> f32 {
    let far = distance / spread;
    far * far / 2.0
}
