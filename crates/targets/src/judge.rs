//! What can really be clicked, typed into or scrolled.
//!
//! Programs describe everything on the screen, plain text included. A line of
//! a numbered list on a web page is a "list item" just like a file in a
//! folder, so the kind alone says too little. What counts is what a thing can
//! do: be pressed, switched, chosen, opened, written in or scrolled.

use crate::sort::Found;
use model::{Area, TargetKind};

/// What a program says a thing is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(missing_docs)] // UI Automation's own words.
pub enum Control {
    Button,
    CheckBox,
    Combo,
    Edit,
    Link,
    ListItem,
    MenuItem,
    Radio,
    ScrollBar,
    Slider,
    Tab,
    Text,
    Image,
    /// Boxes around other things: groups, panes, lists, tables and pages.
    Around,
}

/// What can be done with a thing. Bits, so that one number holds them all.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Can(pub u8);

impl Can {
    /// Pressed, like a button.
    pub const INVOKE: Self = Self(1);
    /// Switched on and off.
    pub const TOGGLE: Self = Self(2);
    /// Chosen from several.
    pub const SELECT: Self = Self(4);
    /// Opened and closed.
    pub const EXPAND: Self = Self(8);
    /// Moved under its frame.
    pub const SCROLL: Self = Self(16);
    /// Reached with the Tab key.
    pub const FOCUS: Self = Self(32);
    /// It shows a text that nobody can change.
    pub const READ_ONLY: Self = Self(64);

    /// Both together.
    #[must_use]
    pub const fn and(self, more: Self) -> Self {
        Self(self.0 | more.0)
    }

    const fn any(self, of: Self) -> bool {
        self.0 & of.0 != 0
    }
}

/// One thing, as its program describes it, in the order of the program's own
/// tree: a box comes before what is in it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Thing {
    /// Where it is.
    pub area: Area,
    /// What it is.
    pub control: Control,
    /// What can be done with it.
    pub can: Can,
    /// Made from the name that its program gives it, or zero without one.
    pub name: u64,
}

const ACTS: Can = Can::INVOKE.and(Can::TOGGLE).and(Can::SELECT).and(Can::EXPAND);

/// Looks at one thing by itself.
fn alone(thing: &Thing) -> Option<TargetKind> {
    let can = thing.can;
    let acts = can.any(ACTS);
    let clicks = match thing.control {
        // Nobody makes one of these for show.
        Control::Button
        | Control::CheckBox
        | Control::Combo
        | Control::Link
        | Control::MenuItem
        | Control::Radio
        | Control::Slider
        | Control::Tab => true,
        Control::Edit if can.any(Can::READ_ONLY) && !can.any(Can::FOCUS) => false,
        Control::Edit => return Some(TargetKind::Text),
        // A file in a folder can be chosen. A line of an article can't.
        Control::ListItem => acts,
        // Words are never a target of their own. If they can be clicked, then
        // because of the link or button that they are in.
        Control::Text | Control::ScrollBar => false,
        // Some pages make buttons of plain boxes. Those that mean it can be
        // reached with the Tab key too.
        Control::Image | Control::Around => acts && can.any(Can::FOCUS),
    };
    if clicks { Some(TargetKind::Click) } else { can.any(Can::SCROLL).then_some(TargetKind::Scroll) }
}

fn room(area: Area) -> f32 {
    let size = area.size();
    size.x.max(0.0) * size.y.max(0.0)
}

fn holds(outer: Area, inner: Area) -> bool {
    let slack = 1.5;
    inner.min.x >= outer.min.x - slack
        && inner.min.y >= outer.min.y - slack
        && inner.max.x <= outer.max.x + slack
        && inner.max.y <= outer.max.y + slack
}

/// Shares of the window above which something is a part of the page and not a
/// thing on it.
const PART_OF_THE_PAGE: f32 = 0.4;
/// Shares of the outer one that an inner thing covers when both are the same
/// for a hand.
const THE_SAME: f32 = 0.6;

/// Picks what can be used from everything in one window. `place` is the
/// window's place from the front.
#[must_use]
pub fn usable(things: &[Thing], window: Area, place: usize) -> Vec<Found> {
    let bars: Vec<Area> = things.iter().filter(|t| t.control == Control::ScrollBar).map(|t| t.area).collect();
    let most = room(window) * PART_OF_THE_PAGE;
    let mut kept: Vec<(Found, Control)> = Vec::with_capacity(things.len());
    for thing in things {
        let Some(kind) = alone(thing) else { continue };
        let clicks = kind == TargetKind::Click;
        // The arrows of a scroll bar. The stick scrolls better.
        if clicks && bars.iter().any(|bar| holds(*bar, thing.area)) {
            continue;
        }
        if clicks && room(thing.area) > most {
            continue;
        }
        if clicks {
            // Boxes come before what is in them, so only what was kept last
            // can hold this one.
            while let Some((outer, control)) = kept.last() {
                let inside = outer.kind == TargetKind::Click && holds(outer.area, thing.area);
                let share = room(thing.area) / room(outer.area).max(1.0);
                let only_a_box = matches!(control, Control::Around | Control::Image);
                if inside && (only_a_box || share >= THE_SAME) {
                    kept.pop();
                } else {
                    break;
                }
            }
        }
        kept.push((Found { window: place, area: thing.area, kind, name: thing.name }, thing.control));
    }
    kept.into_iter().map(|(found, _)| found).collect()
}

#[cfg(test)]
mod tests;
