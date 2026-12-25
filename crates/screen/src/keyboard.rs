//! The app's own keyboard: keys, pointer, swipe and guesses.

use crate::ButtonNames;
use crate::canvas::{Align, Canvas};
use crate::motion::id;
use crate::theme::{self as t, Theme};
use brain::{Shift, Slot, View};
use keys::Key;
use model::{Area, Button, Vec2};
use tiny_skia::PathBuilder;

/// Space between keys, in key widths.
const GAP: f32 = 0.08;
const PICK_HEIGHT: f32 = 0.62;
/// Height of the row of guesses with the space under it, in key widths.
pub(crate) const PICKS: f32 = PICK_HEIGHT + 0.16;

/// Draws it with its top left corner at `at`, `width` units wide.
pub(crate) fn draw(c: &mut Canvas, theme: &Theme, view: &View, names: ButtonNames, at: Vec2, width: f32) {
    let key = width / keys::WIDTH;
    picks(c, theme, view, names, at, width, key);
    let top = at.y + PICKS * key;
    let place = |p: Vec2| Vec2::new(at.x + p.x * key, top + p.y * key);
    for k in Key::all() {
        one_key(c, theme, view, k, place(k.center()), key);
    }
    if view.trail.len() > 1 {
        let points: Vec<Vec2> = view.trail.iter().map(|p| place(*p)).collect();
        // Every swipe is another shape, so it gets a number from its points.
        let whose = points.iter().fold(id("trail", points.len()), |all, p| {
            crate::raster::mixed(all, u64::from(p.x.to_bits()) << 32 | u64::from(p.y.to_bits()))
        });
        let line = || {
            let mut path = PathBuilder::new();
            for (i, p) in points.iter().enumerate() {
                if i == 0 { path.move_to(p.x, p.y) } else { path.line_to(p.x, p.y) }
            }
            path.finish()
        };
        c.stroke(whose, line, Vec2::ZERO, 1.0, key * 0.13, theme.accent.fade(0.6));
    }
    if let Some(pointer) = view.pointer {
        // Hollow, so the letter underneath stays readable.
        let at = place(pointer);
        c.ring(at, key * 0.24, key * 0.09, theme.back.fade(0.6));
        c.ring(at, key * 0.22, key * 0.05, if view.frozen { theme.faint } else { theme.text });
    }
}

fn one_key(c: &mut Canvas, theme: &Theme, view: &View, k: Key, middle: Vec2, key: f32) {
    let half = Vec2::new(key * (1.0 - GAP), key * (1.0 - GAP)) * 0.5;
    let area = Area { min: middle - half, max: middle + half };
    let lit = view.lit.contains(&k);
    let quiet = !k.is_letter() && view.layer != keys::Layer::Symbols;
    let (fill, ink) = match (lit, quiet) {
        (true, _) => (theme.accent, theme.on_accent),
        (false, true) => (theme.card, theme.soft),
        (false, false) => (theme.raised, theme.text),
    };
    c.fill(area, key * 0.16, fill);
    let face = t::Type { size: key * 0.33, ..if lit { t::STRONG } else { t::NAME } };
    let label = k.types(view.layer).to_string();
    c.text(&label, middle + Vec2::new(0.0, face.size * 0.36), face, Align::Center, ink);
}

fn picks(c: &mut Canvas, theme: &Theme, view: &View, names: ButtonNames, at: Vec2, width: f32, key: f32) {
    let slots =
        [(Slot::Left, Button::DpadLeft), (Slot::Middle, Button::Up), (Slot::Right, Button::DpadRight)];
    let space = key * 0.12;
    let size = Vec2::new((width - 2.0 * space) / 3.0, key * PICK_HEIGHT);
    for (i, (slot, button)) in slots.into_iter().enumerate() {
        let min = Vec2::new(at.x + (size.x + space) * i as f32, at.y);
        let area = Area { min, max: min + size };
        c.fill(area, key * 0.14, theme.card);
        let Some((word, typed)) = view.offers.at(slot) else { continue };
        let word = match view.shift {
            Shift::Caps => word.to_uppercase(),
            Shift::Off | Shift::Once => word.to_owned(),
        };
        if typed {
            c.edge(area, key * 0.14, 1.5, theme.accent);
        }
        let base = area.middle().y + 6.0;
        c.text(
            &word,
            Vec2::new(area.middle().x, base),
            t::Type { size: 18.0, ..t::STRONG },
            Align::Center,
            theme.text,
        );
        let note = if typed { "typed" } else { names.of(button) };
        c.text(note, Vec2::new(min.x + 14.0, base), t::SMALL, Align::Left, theme.faint);
    }
}
