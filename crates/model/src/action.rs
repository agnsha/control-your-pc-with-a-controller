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
