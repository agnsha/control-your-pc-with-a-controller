//! What is printed on the buttons.

use model::{Button, PadFamily};

/// What this controller prints on its buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ButtonNames(pub PadFamily);

impl ButtonNames {
    /// The name of one button.
    #[must_use]
    pub const fn of(self, button: Button) -> &'static str {
        // PlayStation, Xbox, Nintendo.
        let names: [&'static str; 3] = match button {
            Button::Bottom => ["Cross", "A", "B"],
            Button::Right => ["Circle", "B", "A"],
            Button::Left => ["Square", "X", "Y"],
            Button::Top => ["Triangle", "Y", "X"],
            Button::LeftStick => ["L3", "Left stick", "Left stick"],
            Button::RightStick => ["R3", "Right stick", "Right stick"],
            Button::L1 => ["L1", "LB", "L"],
            Button::R1 => ["R1", "RB", "R"],
            Button::Share => ["Share", "View", "Minus"],
            Button::Options => ["Options", "Menu", "Plus"],
            Button::Home => ["PS", "Xbox", "Home"],
            Button::Up => ["Up", "Up", "Up"],
            Button::Down => ["Down", "Down", "Down"],
            Button::DpadLeft => ["Left", "Left", "Left"],
            Button::DpadRight => ["Right", "Right", "Right"],
            Button::Touchpad => ["Touchpad", "Touchpad", "Touchpad"],
            Button::Mute => ["Mute", "Mute", "Capture"],
        };
        let [sony, xbox, nintendo] = names;
        match self.0 {
            PadFamily::DualShock4 | PadFamily::DualSense => sony,
            PadFamily::Xbox | PadFamily::Other => xbox,
            PadFamily::Nintendo => nintendo,
        }
    }

    /// The right trigger.
    #[must_use]
    pub const fn right_trigger(self) -> &'static str {
        match self.0 {
            PadFamily::DualShock4 | PadFamily::DualSense => "R2",
            PadFamily::Xbox | PadFamily::Other => "RT",
            PadFamily::Nintendo => "ZR",
        }
    }

    /// The left trigger.
    #[must_use]
    pub const fn left_trigger(self) -> &'static str {
        match self.0 {
            PadFamily::DualShock4 | PadFamily::DualSense => "L2",
            PadFamily::Xbox | PadFamily::Other => "LT",
            PadFamily::Nintendo => "ZL",
        }
    }
}
