use crate::{TextEdit, Vec2};

/// The only things the brain can ask for.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    /// Change the text in the app that is in front.
    Edit(TextEdit),
    /// Move the pointer by this much, in pixels.
    MoveBy(Vec2),
    /// Put the pointer here, in pixels of the whole desktop.
    MoveTo(Vec2),
    /// Turn the wheel, in notches. Right and down are positive.
    Scroll(Vec2),
    /// Press a key or mouse button and keep it down.
    Down(PcKey),
    /// Let go of it. Does nothing when it is not down.
    Up(PcKey),
    /// Let go of everything that is down.
    ReleaseAll,
    /// Move the window in front, and make it larger, both in pixels.
    Window {
        /// Right and down.
        by: Vec2,
        /// Wider and higher.
        grow: Vec2,
    },
    /// Let the person feel or see something on the controller.
    Feel(Feel),
}

/// Keys and mouse buttons the app can hold down.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[allow(missing_docs)] // They are what they are called.
pub enum PcKey {
    MouseLeft,
    MouseRight,
    MouseMiddle,
    Enter,
    Escape,
    Tab,
    Shift,
    Ctrl,
    Alt,
    Windows,
    Up,
    Down,
    Left,
    Right,
    PrintScreen,
    Back,
    VolumeUp,
    VolumeDown,
    Mute,
    PlayPause,
    /// The full stop, for the emoji panel with the Windows key.
    Period,
    H,
    W,
    Backspace,
    C,
    D,
    T,
    V,
    Z,
    F5,
    F11,
    NextTrack,
    PreviousTrack,
    Forward,
    F,
    PageUp,
    PageDown,
}

impl PcKey {
    /// Every key, in the order of their numbers.
    pub const ALL: [Self; 37] = [
        Self::MouseLeft,
        Self::MouseRight,
        Self::MouseMiddle,
        Self::Enter,
        Self::Escape,
        Self::Tab,
        Self::Shift,
        Self::Ctrl,
        Self::Alt,
        Self::Windows,
        Self::Up,
        Self::Down,
        Self::Left,
        Self::Right,
        Self::PrintScreen,
        Self::Back,
        Self::VolumeUp,
        Self::VolumeDown,
        Self::Mute,
        Self::PlayPause,
        Self::Period,
        Self::H,
        Self::W,
        Self::Backspace,
        Self::C,
        Self::D,
        Self::T,
        Self::V,
        Self::Z,
        Self::F5,
        Self::F11,
        Self::NextTrack,
        Self::PreviousTrack,
        Self::Forward,
        Self::F,
        Self::PageUp,
        Self::PageDown,
    ];
}

/// Something to feel or see on the controller.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Feel {
    /// A tick, as when crossing onto another key.
    Tick,
    /// A longer buzz for a mistake.
    Buzz,
    /// Colour of the light bar: red, green, blue.
    Light(u8, u8, u8),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_key_is_listed_at_its_own_number() {
        for (i, key) in PcKey::ALL.into_iter().enumerate() {
            assert_eq!(key as usize, i, "{key:?}");
        }
        assert_eq!(PcKey::PageDown as usize + 1, PcKey::ALL.len(), "a new last key belongs in the list too");
    }
}
