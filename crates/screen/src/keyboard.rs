//! The on-screen keyboard: keys, pointer, swipe and guesses.

use crate::ButtonNames;
use crate::canvas::{Align, Canvas, Weight};
use crate::theme as t;
use brain::{Shift, Slot, View};
use keys::Key;
use model::{Button, Vec2};

/// Space between keys, in key widths.
const GAP: f32 = 0.07;
const PICK_HEIGHT: f32 = 0.62;
const PICK_GAP: f32 = 0.16;
/// Height of the row of guesses with the space under it, in key widths.
pub(crate) const PICKS_SHARE: f32 = PICK_HEIGHT + PICK_GAP;

/// Draws the keyboard with its top left corner at `at`, `width` page units
/// wide. Returns its height, guesses included.
pub fn draw_keyboard(
    canvas: &mut Canvas,
    view: &View,
    names: ButtonNames,
    picks: bool,
    at: Vec2,
    width: f32,
) -> f32 {
    let key = width / keys::WIDTH;
    let mut top = at.y;
    if picks {
        draw_picks(canvas, view, names, at, width, key);
        top += PICKS_SHARE * key;
    }
    let place = |p: Vec2| Vec2::new(at.x + p.x * key, top + p.y * key);
    for k in Key::all() {
        draw_key(canvas, view, k, place(k.center()), key);
    }
    if view.trail.len() > 1 {
        canvas.trail(view.trail.iter().map(|p| place(*p)), key * 0.13, t::ACCENT.fade(150));
    }
    if let Some(pointer) = view.pointer {
        // Hollow, so the letter underneath stays readable.
        let at = place(pointer);
        let ink = if view.frozen { t::TEXT_FAINT } else { t::TEXT };
        canvas.ring(at, key * 0.2, key * 0.1, t::BACKGROUND.fade(150));
        canvas.ring(at, key * 0.2, key * 0.05, ink);
    }
    top + keys::HEIGHT * key - at.y
}

fn draw_key(canvas: &mut Canvas, view: &View, k: Key, middle: Vec2, key: f32) {
    let size = Vec2::new(key * (1.0 - GAP), key * (1.0 - GAP));
    let corner = middle - size * 0.5;
    let lit = view.lit.contains(&k);
    let quiet = !k.is_letter() && view.layer != keys::Layer::Symbols;
    let (fill, ink) = match (lit, quiet) {
        (true, _) => (t::ACCENT, t::ON_ACCENT),
        (false, true) => (t::KEY_QUIET, t::TEXT_SOFT),
        (false, false) => (t::KEY, t::TEXT),
    };
    canvas.rounded(corner, size, key * 0.14, fill);
    let label = k.types(view.layer).to_string();
    let at = middle + Vec2::new(0.0, t::SIZE_KEY * 0.36);
    let weight = if lit { Weight::Bold } else { Weight::Regular };
    canvas.text(&label, at, t::SIZE_KEY, weight, Align::Center, ink);
}

fn draw_picks(canvas: &mut Canvas, view: &View, names: ButtonNames, at: Vec2, width: f32, key: f32) {
    let slots =
        [(Slot::Left, Button::DpadLeft), (Slot::Middle, Button::Up), (Slot::Right, Button::DpadRight)];
    let space = key * 0.12;
    let size = Vec2::new((width - 2.0 * space) / 3.0, key * PICK_HEIGHT);
    let baseline = size.y / 2.0 + t::SIZE_BODY * 0.36;
    for (i, (slot, button)) in slots.into_iter().enumerate() {
        let corner = Vec2::new(at.x + (size.x + space) * i as f32, at.y);
        canvas.rounded(corner, size, key * 0.12, t::PANEL);
        let Some((word, typed)) = view.offers.at(slot) else { continue };
        let word = match view.shift {
            Shift::Caps => word.to_uppercase(),
            Shift::Off | Shift::Once => word.to_owned(),
        };
        if typed {
            canvas.outline(corner, size, key * 0.12, 2.0, t::ACCENT);
        }
        let middle = Vec2::new(corner.x + size.x / 2.0, corner.y + baseline);
        canvas.text(&word, middle, t::SIZE_BODY + 3.0, Weight::Bold, Align::Center, t::TEXT);
        let edge = Vec2::new(corner.x + 14.0, corner.y + baseline);
        let note = if typed { "typed" } else { names.of(button) };
        canvas.text(note, edge, t::SIZE_SMALL, Weight::Regular, Align::Left, t::TEXT_FAINT);
    }
}
