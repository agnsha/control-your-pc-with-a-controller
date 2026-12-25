//! Which windows to look into, and what of their contents can be seen.

use model::tuning::looking as tune;
use model::{Area, Target, TargetKind};

/// A window on the desktop.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame<Id> {
    /// How the system calls it.
    pub id: Id,
    /// Where it is.
    pub area: Area,
}

/// Something found in a window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Found {
    /// Place of its window, counted from the front.
    pub window: usize,
    /// Where it is.
    pub area: Area,
    /// What it is for.
    pub kind: TargetKind,
    /// See [`crate::Thing::name`].
    pub name: u64,
}

fn overlap(a: Area, b: Area) -> Option<Area> {
    let both = Area {
        min: model::Vec2::new(a.min.x.max(b.min.x), a.min.y.max(b.min.y)),
        max: model::Vec2::new(a.max.x.min(b.max.x), a.max.y.min(b.max.y)),
    };
    let size = both.size();
    (size.x > 0.0 && size.y > 0.0).then_some(both)
}

/// Picks the windows to look into, from the front to the back. The rest is
/// off this screen or hidden behind another window.
pub fn worth_looking<Id: Copy>(front_to_back: &[Frame<Id>], screen: Area) -> Vec<usize> {
    let mut picked: Vec<(usize, Area)> = Vec::new();
    for (i, frame) in front_to_back.iter().enumerate() {
        let Some(seen) = overlap(frame.area, screen) else { continue };
        if picked.iter().any(|(_, higher)| overlap(*higher, seen) == Some(seen)) {
            continue;
        }
        picked.push((i, seen));
        if picked.len() == tune::WINDOWS {
            break;
        }
    }
    picked.into_iter().map(|(i, _)| i).collect()
}

/// Keeps what can be seen and clicked, cut to its window and the screen.
/// `front` is the place of the window in use. That is not always the first:
/// the taskbar floats above it.
pub fn tidy<Id: Copy>(
    found: &[Found],
    front_to_back: &[Frame<Id>],
    front: usize,
    screen: Area,
) -> Vec<Target> {
    let mut targets: Vec<Target> = Vec::new();
    for thing in found {
        let Some(frame) = front_to_back.get(thing.window) else { continue };
        let seen = overlap(thing.area, frame.area).and_then(|a| overlap(a, screen));
        let Some(area) = seen else { continue };
        let size = area.size();
        if size.x < tune::SMALLEST || size.y < tune::SMALLEST {
            continue;
        }
        let middle = area.middle();
        if front_to_back.iter().take(thing.window).any(|higher| higher.area.contains(middle)) {
            continue;
        }
        // A button and the text on it often report the same place twice.
        if targets.last().is_some_and(|t| t.area == area) {
            continue;
        }
        targets.push(Target {
            area,
            kind: thing.kind,
            in_front: thing.window == front,
            mark: match thing.name {
                0 => Target::mark_of(thing.area, thing.kind, frame.area),
                name => Target::mark_named(name, thing.kind, size),
            },
            likely: 0.0,
        });
        if targets.len() == tune::MOST {
            break;
        }
    }
    targets
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Area = Area::new(0.0, 0.0, 1000.0, 800.0);

    fn frame(id: u8, left: f32, top: f32, right: f32, bottom: f32) -> Frame<u8> {
        Frame { id, area: Area::new(left, top, right, bottom) }
    }

    fn found(window: usize, left: f32, top: f32, right: f32, bottom: f32) -> Found {
        Found { window, area: Area::new(left, top, right, bottom), kind: TargetKind::Click, name: 0 }
    }

    #[test]
    fn hidden_windows_and_those_on_other_screens_are_skipped() {
        let windows = [
            frame(1, 0.0, 760.0, 1000.0, 800.0),  // the taskbar
            frame(2, 1200.0, 0.0, 1500.0, 500.0), // on another screen
            frame(3, -8.0, -8.0, 1008.0, 760.0),  // filling the rest
            frame(4, 100.0, 100.0, 400.0, 400.0), // behind it
            frame(5, 0.0, 0.0, 1000.0, 800.0),    // peeks out nowhere, but no single window hides it
        ];
        assert_eq!(worth_looking(&windows, SCREEN), [0, 2, 4]);
    }

    #[test]
    fn a_long_row_of_windows_is_cut_short() {
        let windows: Vec<Frame<u8>> =
            (0..20).map(|i| frame(i, f32::from(i) * 10.0, 0.0, f32::from(i) * 10.0 + 5.0, 50.0)).collect();
        assert_eq!(worth_looking(&windows, SCREEN).len(), tune::WINDOWS);
    }

    #[test]
    fn a_button_under_another_window_is_no_target() {
        let windows = [frame(1, 200.0, 200.0, 400.0, 400.0), frame(2, 0.0, 0.0, 1000.0, 800.0)];
        let things = [
            found(1, 250.0, 250.0, 300.0, 280.0),
            found(1, 20.0, 20.0, 80.0, 50.0),
            found(0, 250.0, 250.0, 300.0, 280.0),
        ];
        let left: Vec<f32> = tidy(&things, &windows, 0, SCREEN).iter().map(|t| t.area.min.x).collect();
        assert_eq!(left, [20.0, 250.0]);
    }

    #[test]
    fn a_half_scrolled_line_is_cut_to_what_can_be_seen() {
        let windows = [frame(1, 0.0, 100.0, 500.0, 300.0)];
        let line = tidy(&[found(0, 0.0, 280.0, 900.0, 330.0)], &windows, 0, SCREEN);
        assert_eq!(line[0].area, Area::new(0.0, 280.0, 500.0, 300.0));
        assert_eq!(
            tidy(&[found(0, 0.0, 297.0, 900.0, 330.0)], &windows, 0, SCREEN),
            [],
            "too thin to aim at"
        );
    }

    #[test]
    fn doubles_and_broken_places_are_dropped() {
        let windows = [frame(1, 0.0, 0.0, 1000.0, 800.0)];
        let things = [
            found(0, 10.0, 10.0, 60.0, 40.0),
            found(0, 10.0, 10.0, 60.0, 40.0),
            found(0, 80.0, 80.0, 20.0, 20.0),
            found(0, f32::NAN, 0.0, 50.0, 50.0),
            found(9, 100.0, 100.0, 200.0, 200.0),
        ];
        let kept = tidy(&things, &windows, 0, SCREEN);
        assert_eq!(kept.first().map(|t| t.area), Some(Area::new(10.0, 10.0, 60.0, 40.0)));
        assert!(kept.iter().all(|t| t.area.min.is_finite() && SCREEN.contains(t.area.middle())), "{kept:?}");
        assert!(kept.len() <= 2);
    }

    #[test]
    fn the_taskbar_above_the_window_in_use_does_not_count_as_in_front() {
        let windows = [frame(1, 0.0, 760.0, 1000.0, 800.0), frame(2, 0.0, 0.0, 1000.0, 760.0)];
        let things = [found(0, 0.0, 760.0, 40.0, 800.0), found(1, 100.0, 100.0, 200.0, 130.0)];
        let in_front: Vec<bool> = tidy(&things, &windows, 1, SCREEN).iter().map(|t| t.in_front).collect();
        assert_eq!(in_front, [false, true]);
    }

    #[test]
    fn a_thing_keeps_its_mark_when_its_window_moves() {
        let mark = |x: f32, y: f32| {
            let windows = [frame(1, x, y, x + 500.0, y + 400.0)];
            tidy(&[found(0, x + 60.0, y + 48.0, x + 160.0, y + 78.0)], &windows, 0, SCREEN)[0].mark
        };
        assert_eq!(mark(0.0, 0.0), mark(220.0, 130.0));
        let windows = [frame(1, 0.0, 0.0, 500.0, 400.0)];
        let other = tidy(&[found(0, 200.0, 48.0, 300.0, 78.0)], &windows, 0, SCREEN)[0].mark;
        assert_ne!(mark(0.0, 0.0), other);
    }
}
