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
    /// Open what the shortcut of this number, from 0, stands for.
    Open(u8),
    /// Put the pointer in the middle of the next screen.
    NextScreen,
    /// One step of the quick menu, which the desktop side of the app shows.
    Menu(MenuStep),
    /// Ask the window in front to close, but never the desktop or taskbar.
    CloseWindow,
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

/// What happens in the quick menu, in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuStep {
    /// Show it, from its beginning.
    Open,
    /// Go along it.
    Up,
    /// Go along it.
    Down,
    /// Go along it.
    Left,
    /// Go along it.
    Right,
    /// The group before this one.
    GroupBefore,
    /// The group after this one.
    GroupAfter,
    /// Do what is chosen. The menu closes right after.
    Choose,
    /// Put it away.
    Close,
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
    /// Any other key, by Windows' number for it, for a person's shortcuts.
    Vk(u8),
}

impl PcKey {
    /// Where the numbers of [`PcKey::Vk`] begin.
    const OTHERS: u16 = 256;

    /// A number for this key, to tell another process about it.
    #[must_use]
    #[allow(clippy::wildcard_enum_match_arm)] // All others have their place in the list.
    pub fn number(self) -> u16 {
        match self {
            Self::Vk(code) => Self::OTHERS + u16::from(code),
            named => Self::ALL.iter().position(|k| *k == named).map_or(u16::MAX, |i| i as u16),
        }
    }

    /// The key of a number. `None` for a number that stands for none.
    #[must_use]
    pub fn from_number(number: u16) -> Option<Self> {
        match number.checked_sub(Self::OTHERS) {
            Some(code) => u8::try_from(code).ok().map(Self::Vk),
            None => Self::ALL.get(usize::from(number)).copied(),
        }
    }

    /// Every key with a name, in the order of their numbers.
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
            assert_eq!(usize::from(key.number()), i, "{key:?}");
        }
        for key in PcKey::ALL.into_iter().chain([PcKey::Vk(0), PcKey::Vk(255)]) {
            assert_eq!(PcKey::from_number(key.number()), Some(key));
        }
        assert_eq!(PcKey::from_number(99), None);
    }
}
