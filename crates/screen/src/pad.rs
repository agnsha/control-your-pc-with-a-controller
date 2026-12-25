//! The picture of a controller, of no particular make. What is pressed on the
//! real one lights up on it.

use crate::canvas::Moved;
use crate::facts::Shown;
use crate::motion::id;
use crate::theme::Ink;
use crate::ui::Ui;
use model::{Area, Button, Vec2};
use tiny_skia::{Path, PathBuilder};

/// A part of the controller that the guide points at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Spot {
    LeftStick,
    RightStick,
    RightTrigger,
    Key(Button),
    /// Share and Options.
    Both,
}

const LEFT_STICK: Vec2 = Vec2::new(-57.0, 34.0);
const RIGHT_STICK: Vec2 = Vec2::new(57.0, 34.0);
const ARROWS: Vec2 = Vec2::new(-122.0, -20.0);
const FOUR: Vec2 = Vec2::new(122.0, -20.0);

const fn key_place(button: Button) -> (Vec2, f32) {
    match button {
        Button::Top => (Vec2::new(FOUR.x, FOUR.y - 25.0), 11.5),
        Button::Bottom => (Vec2::new(FOUR.x, FOUR.y + 25.0), 11.5),
        Button::Left => (Vec2::new(FOUR.x - 25.0, FOUR.y), 11.5),
        Button::Right => (Vec2::new(FOUR.x + 25.0, FOUR.y), 11.5),
        Button::Up => (Vec2::new(ARROWS.x, ARROWS.y - 20.0), 9.0),
        Button::Down => (Vec2::new(ARROWS.x, ARROWS.y + 20.0), 9.0),
        Button::DpadLeft => (Vec2::new(ARROWS.x - 20.0, ARROWS.y), 9.0),
        Button::DpadRight => (Vec2::new(ARROWS.x + 20.0, ARROWS.y), 9.0),
        Button::Share => (Vec2::new(-79.0, -58.0), 8.0),
        Button::Options => (Vec2::new(79.0, -58.0), 8.0),
        Button::L1 => (Vec2::new(-122.0, -86.0), 16.0),
        Button::R1 => (Vec2::new(122.0, -86.0), 16.0),
        Button::LeftStick => (LEFT_STICK, 26.0),
        Button::RightStick => (RIGHT_STICK, 26.0),
        Button::Touchpad => (Vec2::new(0.0, -34.0), 30.0),
        Button::Home | Button::Mute => (Vec2::new(0.0, 32.0), 8.0),
    }
}

/// One side of the body, from the middle of the top to the middle of the
/// bottom. The other side is the same, turned over.
const SIDE: [[f32; 6]; 7] = [
    [40.0, -72.0, 82.0, -72.0, 96.0, -74.0],
    [120.0, -78.0, 150.0, -80.0, 166.0, -64.0],
    [186.0, -44.0, 204.0, 30.0, 206.0, 66.0],
    [207.0, 98.0, 196.0, 118.0, 176.0, 118.0],
    [156.0, 118.0, 146.0, 102.0, 132.0, 80.0],
    [118.0, 60.0, 100.0, 62.0, 78.0, 62.0],
    [50.0, 62.0, 30.0, 58.0, 0.0, 58.0],
];

fn body() -> Option<Path> {
    let mut path = PathBuilder::new();
    path.move_to(0.0, -72.0);
    for [a, b, c, d, x, y] in SIDE {
        path.cubic_to(a, b, c, d, x, y);
    }
    // Back along the other side, from the last curve to the first.
    let mut from = SIDE.iter().rev().skip(1).map(|c| (c[4], c[5])).chain([(0.0, -72.0)]);
    for [a, b, c, d, ..] in SIDE.into_iter().rev() {
        let (x, y) = from.next()?;
        path.cubic_to(-c, d, -a, b, -x, y);
    }
    path.close();
    path.finish()
}

/// Draws it, about 412 wide and 230 high at a zoom of 1.
pub(crate) fn draw(ui: &mut Ui, middle: Vec2, zoom: f32, pad: &Shown, points_at: Option<Spot>) {
    let there = ui.m.fade(id("pad there", 0), pad.name.is_some());
    let how = Moved { by: middle, zoom, about: Vec2::ZERO, fade: 0.45 + 0.55 * there };
    ui.moved(how, |ui| parts(ui, pad, points_at));
}

fn area(middle: Vec2, wide: f32, high: f32) -> Area {
    let by = Vec2::new(wide / 2.0, high / 2.0);
    Area { min: middle - by, max: middle + by }
}

fn parts(ui: &mut Ui, pad: &Shown, points_at: Option<Spot>) {
    let theme = ui.t;
    let [top, below] = theme.pad;
    let lit =
        |ui: &mut Ui, button: Button| ui.m.fade(id("pad key", button as usize), pad.buttons.has(button));
    // Light under it, and its shadow.
    ui.c.shadow(area(Vec2::new(0.0, 70.0), 330.0, 70.0), 35.0, 34.0, 26.0, theme.shadow.fade(0.4));

    for (side, trigger, shoulder) in [(-1.0, pad.triggers[0], Button::L1), (1.0, pad.triggers[1], Button::R1)]
    {
        let trigger = trigger.clamp(0.0, 1.0);
        // The trigger goes in as it is pulled.
        let place = area(Vec2::new(side * 122.0, -102.0 + trigger * 7.0), 58.0, 32.0);
        let (light, deep) = if theme.dark {
            (top, below)
        } else {
            (below.mix(theme.pad_key, 0.15), below.mix(theme.pad_key, 0.5))
        };
        ui.c.fade_down(place, 13.0, light, deep);
        ui.c.edge(place, 13.0, 1.0, theme.line);
        ui.c.fill(place, 13.0, theme.accent.fade(trigger));
        let down = lit(ui, shoulder);
        let place = area(Vec2::new(side * 122.0, -82.0 + down * 2.0), 74.0, 24.0);
        ui.c.fade_down(place, 10.0, top.mix(theme.accent, down), below.mix(theme.accent, down));
        ui.c.edge(place, 10.0, 1.0, theme.line);
    }

    ui.c.path_down(id("pad body", 0), Vec2::ZERO, 1.0, (top, below), body);
    ui.c.stroke(
        id("pad edge", 0),
        body,
        Vec2::ZERO,
        1.0,
        1.2,
        if theme.dark { theme.shine } else { theme.line },
    );

    // The touchpad, with the fingers on it.
    let down = lit(ui, Button::Touchpad);
    let touchpad = area(Vec2::new(0.0, -34.0), 124.0, 62.0);
    let plate = below.mix(theme.pad_key, 0.28);
    ui.c.fill(touchpad, 10.0, plate.mix(theme.accent, down * 0.8));
    ui.c.edge(touchpad, 10.0, 1.0, theme.line);
    for finger in pad.touches.into_iter().flatten() {
        let at = touchpad.min + Vec2::new(8.0 + finger.x * 108.0, 8.0 + finger.y * 46.0);
        ui.c.dot(at, 9.0, theme.accent.fade(0.3));
        ui.c.dot(at, 5.0, theme.accent);
    }
    for button in [Button::Share, Button::Options] {
        let down = lit(ui, button);
        let place = area(key_place(button).0, 8.0, 18.0);
        ui.c.fill(place, 4.0, theme.pad_key.mix(theme.accent, down));
    }
    let home = lit(ui, Button::Home);
    ui.c.dot(key_place(Button::Home).0, 7.0, theme.pad_key.mix(theme.accent, home));

    for (button, turn) in [
        (Button::Up, "chevron-up"),
        (Button::Down, "chevron-down"),
        (Button::DpadLeft, "chevron-left"),
        (Button::DpadRight, "chevron-right"),
    ] {
        let down = lit(ui, button);
        let (place, _) = key_place(button);
        let ink = theme.pad_key.mix(theme.accent, down);
        ui.c.fill(area(place, 18.0, 18.0), 5.0, ink);
        ui.c.icon(turn, place, 11.0, Ink { a: 150, ..theme.on_accent });
    }
    // Four signs that no maker owns: a dot in the place of each button.
    for button in [Button::Top, Button::Bottom, Button::Left, Button::Right] {
        let down = lit(ui, button);
        let (place, size) = key_place(button);
        ui.c.dot(place + Vec2::new(0.0, 1.5), size, theme.shadow.fade(0.6));
        ui.c.dot(place, size, theme.pad_key.mix(theme.accent, down));
        ui.c.dot(place + (place - FOUR) * 0.16, 2.2, Ink { a: 170, ..theme.on_accent });
    }

    for (hole, stick, button) in
        [(LEFT_STICK, pad.sticks[0], Button::LeftStick), (RIGHT_STICK, pad.sticks[1], Button::RightStick)]
    {
        let pressed = lit(ui, button);
        let pushed = (stick.length() / 0.4).clamp(0.0, 1.0);
        ui.c.dot(hole, 31.0, theme.pad_hole);
        ui.c.ring(hole, 31.0, 1.0, theme.line);
        let at = hole + stick * 10.0;
        ui.c.shadow(area(at, 42.0, 42.0), 21.0, 7.0, 3.0, theme.shadow);
        ui.c.dot(at, 22.0 - pressed, theme.pad_key.mix(theme.accent, pressed.max(pushed * 0.9)));
        ui.c.ring(at, 15.0, 1.5, Ink { a: 46, ..theme.on_accent });
    }

    if let Some(spot) = points_at {
        point(ui, spot);
    }
}

/// Three soft rings around the part that is meant, and then a quiet one that
/// stays.
fn point(ui: &mut Ui, spot: Spot) {
    let (nth, (place, size)) = match spot {
        Spot::LeftStick => (100, (LEFT_STICK, 30.0)),
        Spot::RightStick => (101, (RIGHT_STICK, 30.0)),
        Spot::RightTrigger => (102, (Vec2::new(122.0, -102.0), 24.0)),
        Spot::Key(button) => (button as usize, key_place(button)),
        Spot::Both => {
            point(ui, Spot::Key(Button::Share));
            return point(ui, Spot::Key(Button::Options));
        }
    };
    let ink = ui.t.accent;
    ui.c.ring(place, size + 5.0, 2.0, ink);
    if ui.m.calm {
        return;
    }
    let since = ui.m.since(id("pad points", nth));
    if since < 3.6 {
        ui.m.keep_going();
        let turn = since % 1.2 / 1.2;
        let out = 1.0 - (1.0 - turn) * (1.0 - turn) * (1.0 - turn);
        ui.c.ring(place, size + 5.0 + out * 16.0, 2.0, ink.fade((1.0 - turn) * 0.7));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_body_is_the_same_on_both_sides() {
        let bounds = body().unwrap().bounds();
        assert!((bounds.left() + bounds.right()).abs() < 0.01, "{bounds:?}");
        assert!(bounds.width() > 400.0);
    }
}
