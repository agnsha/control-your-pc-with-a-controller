//! What each button does. The person can change it, also for one program.

use model::{Button, PcKey};

/// Something a button can do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(missing_docs)] // `name` says what each of them is.
pub enum Does {
    Click,
    RightClick,
    MiddleClick,
    Speak,
    Enter,
    Escape,
    Erase,
    Tab,
    Copy,
    Paste,
    Undo,
    Middle,
    StartMenu,
    Windows,
    Taskbar,
    Desktop,
    Screenshot,
    NextTab,
    CloseTab,
    Refresh,
    FullScreen,
    VideoFullScreen,
    Back,
    Forward,
    PlayPause,
    NextTrack,
    PreviousTrack,
    NextSlide,
    PreviousSlide,
    Laser,
    Carry,
    Mute,
    Keyboard,
    NewTab,
    ReopenTab,
    PreviousTab,
    SelectAll,
    Cut,
    Redo,
    Save,
    ClipboardHistory,
    Emoji,
    SnapLeft,
    SnapRight,
    Maximize,
    Minimize,
    NextScreen,
    VolumeUp,
    VolumeDown,
    ZoomIn,
    ZoomOut,
    Shortcut1,
    Shortcut2,
    Shortcut3,
    Shortcut4,
    Shortcut5,
    Shortcut6,
    Shortcut7,
    Shortcut8,
    QuickMenu,
    SlowPointer,
    DragLock,
    MagnifyIn,
    MagnifyOut,
    MagnifyOff,
    Search,
    Settings,
    Explorer,
    NewDesktop,
    PreviousDesktop,
    NextDesktop,
    CloseWindow,
    SayCommand,
    ReadAloud,
    Nothing,
}

/// What stands for what a button does, once it is known not to need more.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Way {
    /// Down as long as the button is.
    Hold(PcKey),
    /// Pressed once, with others held around it.
    Press(&'static [PcKey], PcKey),
    /// One of the person's own, from 0.
    Shortcut(u8),
    /// Needs the rest of the brain.
    Special,
}

impl Does {
    /// All of them, in the order of the list to pick from.
    pub const ALL: [Self; 75] = [
        Self::Click,
        Self::RightClick,
        Self::MiddleClick,
        Self::Speak,
        Self::Enter,
        Self::Escape,
        Self::Erase,
        Self::Tab,
        Self::Copy,
        Self::Paste,
        Self::Undo,
        Self::Middle,
        Self::StartMenu,
        Self::Windows,
        Self::Taskbar,
        Self::Desktop,
        Self::Screenshot,
        Self::NextTab,
        Self::CloseTab,
        Self::Refresh,
        Self::FullScreen,
        Self::VideoFullScreen,
        Self::Back,
        Self::Forward,
        Self::PlayPause,
        Self::NextTrack,
        Self::PreviousTrack,
        Self::NextSlide,
        Self::PreviousSlide,
        Self::Laser,
        Self::Carry,
        Self::Mute,
        Self::Keyboard,
        Self::NewTab,
        Self::ReopenTab,
        Self::PreviousTab,
        Self::SelectAll,
        Self::Cut,
        Self::Redo,
        Self::Save,
        Self::ClipboardHistory,
        Self::Emoji,
        Self::SnapLeft,
        Self::SnapRight,
        Self::Maximize,
        Self::Minimize,
        Self::NextScreen,
        Self::VolumeUp,
        Self::VolumeDown,
        Self::ZoomIn,
        Self::ZoomOut,
        Self::Shortcut1,
        Self::Shortcut2,
        Self::Shortcut3,
        Self::Shortcut4,
        Self::Shortcut5,
        Self::Shortcut6,
        Self::Shortcut7,
        Self::Shortcut8,
        Self::QuickMenu,
        Self::SlowPointer,
        Self::DragLock,
        Self::MagnifyIn,
        Self::MagnifyOut,
        Self::MagnifyOff,
        Self::Search,
        Self::Settings,
        Self::Explorer,
        Self::NewDesktop,
        Self::PreviousDesktop,
        Self::NextDesktop,
        Self::CloseWindow,
        Self::SayCommand,
        Self::ReadAloud,
        Self::Nothing,
    ];

    /// What it is called, in the window and in the settings file.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Click => "Click",
            Self::RightClick => "Right click",
            Self::MiddleClick => "Middle click",
            Self::Speak => "Speak to type",
            Self::Enter => "Enter",
            Self::Escape => "Escape, hold for back",
            Self::Erase => "Erase",
            Self::Tab => "Tab",
            Self::Copy => "Copy",
            Self::Paste => "Paste",
            Self::Undo => "Undo",
            Self::Middle => "Next move, or the middle",
            Self::StartMenu => "Start menu",
            Self::Windows => "Open windows",
            Self::Taskbar => "Taskbar",
            Self::Desktop => "Show the desktop",
            Self::Screenshot => "Screenshot",
            Self::NextTab => "Next tab",
            Self::CloseTab => "Close tab",
            Self::Refresh => "Refresh",
            Self::FullScreen => "Full screen",
            Self::VideoFullScreen => "Video full screen",
            Self::Back => "Back",
            Self::Forward => "Forward",
            Self::PlayPause => "Play or pause",
            Self::NextTrack => "Next track",
            Self::PreviousTrack => "Previous track",
            Self::NextSlide => "Next slide or page",
            Self::PreviousSlide => "Previous slide or page",
            Self::Laser => "Laser dot",
            Self::Carry => "Move the window",
            Self::Mute => "Mute",
            Self::Keyboard => "Controller keyboard",
            Self::NewTab => "New tab",
            Self::ReopenTab => "Reopen closed tab",
            Self::PreviousTab => "Previous tab",
            Self::SelectAll => "Select all",
            Self::Cut => "Cut",
            Self::Redo => "Redo",
            Self::Save => "Save",
            Self::ClipboardHistory => "Clipboard history",
            Self::Emoji => "Emoji panel",
            Self::SnapLeft => "Snap left",
            Self::SnapRight => "Snap right",
            Self::Maximize => "Maximize",
            Self::Minimize => "Minimize",
            Self::NextScreen => "Next screen",
            Self::VolumeUp => "Volume up",
            Self::VolumeDown => "Volume down",
            Self::ZoomIn => "Zoom in",
            Self::ZoomOut => "Zoom out",
            Self::Shortcut1 => "Shortcut 1",
            Self::Shortcut2 => "Shortcut 2",
            Self::Shortcut3 => "Shortcut 3",
            Self::Shortcut4 => "Shortcut 4",
            Self::Shortcut5 => "Shortcut 5",
            Self::Shortcut6 => "Shortcut 6",
            Self::Shortcut7 => "Shortcut 7",
            Self::Shortcut8 => "Shortcut 8",
            Self::QuickMenu => "Quick menu",
            Self::SlowPointer => "Slow pointer while held",
            Self::DragLock => "Drag lock",
            Self::MagnifyIn => "Magnifier: more",
            Self::MagnifyOut => "Magnifier: less",
            Self::MagnifyOff => "Magnifier: off",
            Self::Search => "Windows search",
            Self::Settings => "Windows settings",
            Self::Explorer => "File explorer",
            Self::NewDesktop => "New desktop",
            Self::PreviousDesktop => "Previous desktop",
            Self::NextDesktop => "Next desktop",
            Self::CloseWindow => "Close window",
            Self::SayCommand => "Say a command",
            Self::ReadAloud => "Read aloud",
            Self::Nothing => "Nothing",
        }
    }

    /// Finds one by its name, in capital or small letters.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|d| d.name().eq_ignore_ascii_case(name))
    }

    pub(crate) const fn way(self) -> Way {
        match self {
            Self::Click => Way::Hold(PcKey::MouseLeft),
            Self::RightClick => Way::Hold(PcKey::MouseRight),
            Self::MiddleClick => Way::Hold(PcKey::MouseMiddle),
            Self::Enter => Way::Press(&[], PcKey::Enter),
            Self::Tab => Way::Press(&[], PcKey::Tab),
            Self::Copy => Way::Press(&[PcKey::Ctrl], PcKey::C),
            Self::Paste => Way::Press(&[PcKey::Ctrl], PcKey::V),
            Self::Undo => Way::Press(&[PcKey::Ctrl], PcKey::Z),
            Self::StartMenu => Way::Press(&[], PcKey::Windows),
            Self::Desktop => Way::Press(&[PcKey::Windows], PcKey::D),
            Self::Screenshot => Way::Press(&[PcKey::Windows], PcKey::PrintScreen),
            Self::NextTab => Way::Press(&[PcKey::Ctrl], PcKey::Tab),
            Self::CloseTab => Way::Press(&[PcKey::Ctrl], PcKey::W),
            Self::Refresh => Way::Press(&[], PcKey::F5),
            Self::FullScreen => Way::Press(&[], PcKey::F11),
            // What video sites and most players use.
            Self::VideoFullScreen => Way::Press(&[], PcKey::F),
            Self::Back => Way::Press(&[], PcKey::Back),
            Self::Forward => Way::Press(&[], PcKey::Forward),
            Self::PlayPause => Way::Press(&[], PcKey::PlayPause),
            Self::NextTrack => Way::Press(&[], PcKey::NextTrack),
            Self::PreviousTrack => Way::Press(&[], PcKey::PreviousTrack),
            Self::NextSlide => Way::Press(&[], PcKey::PageDown),
            Self::PreviousSlide => Way::Press(&[], PcKey::PageUp),
            Self::Mute => Way::Press(&[], PcKey::Mute),
            Self::NewTab => Way::Press(&[PcKey::Ctrl], PcKey::T),
            Self::ReopenTab => Way::Press(&[PcKey::Ctrl, PcKey::Shift], PcKey::T),
            Self::PreviousTab => Way::Press(&[PcKey::Ctrl, PcKey::Shift], PcKey::Tab),
            Self::SelectAll => Way::Press(&[PcKey::Ctrl], PcKey::Vk(b'A')),
            Self::Cut => Way::Press(&[PcKey::Ctrl], PcKey::Vk(b'X')),
            Self::Redo => Way::Press(&[PcKey::Ctrl], PcKey::Vk(b'Y')),
            Self::Save => Way::Press(&[PcKey::Ctrl], PcKey::Vk(b'S')),
            Self::ClipboardHistory => Way::Press(&[PcKey::Windows], PcKey::V),
            Self::Emoji => Way::Press(&[PcKey::Windows], PcKey::Period),
            Self::SnapLeft => Way::Press(&[PcKey::Windows], PcKey::Left),
            Self::SnapRight => Way::Press(&[PcKey::Windows], PcKey::Right),
            Self::Maximize => Way::Press(&[PcKey::Windows], PcKey::Up),
            Self::Minimize => Way::Press(&[PcKey::Windows], PcKey::Down),
            Self::VolumeUp => Way::Press(&[], PcKey::VolumeUp),
            Self::VolumeDown => Way::Press(&[], PcKey::VolumeDown),
            Self::ZoomIn => Way::Press(&[PcKey::Ctrl], PcKey::Vk(0xBB)),
            Self::ZoomOut => Way::Press(&[PcKey::Ctrl], PcKey::Vk(0xBD)),
            Self::MagnifyIn => Way::Press(&[PcKey::Windows], PcKey::Vk(0xBB)),
            Self::MagnifyOut => Way::Press(&[PcKey::Windows], PcKey::Vk(0xBD)),
            Self::MagnifyOff => Way::Press(&[PcKey::Windows], PcKey::Escape),
            Self::Search => Way::Press(&[PcKey::Windows], PcKey::Vk(b'S')),
            Self::Settings => Way::Press(&[PcKey::Windows], PcKey::Vk(b'I')),
            Self::Explorer => Way::Press(&[PcKey::Windows], PcKey::Vk(b'E')),
            Self::NewDesktop => Way::Press(&[PcKey::Windows, PcKey::Ctrl], PcKey::Vk(b'D')),
            Self::PreviousDesktop => Way::Press(&[PcKey::Windows, PcKey::Ctrl], PcKey::Left),
            Self::NextDesktop => Way::Press(&[PcKey::Windows, PcKey::Ctrl], PcKey::Right),
            Self::Shortcut1 => Way::Shortcut(0),
            Self::Shortcut2 => Way::Shortcut(1),
            Self::Shortcut3 => Way::Shortcut(2),
            Self::Shortcut4 => Way::Shortcut(3),
            Self::Shortcut5 => Way::Shortcut(4),
            Self::Shortcut6 => Way::Shortcut(5),
            Self::Shortcut7 => Way::Shortcut(6),
            Self::Shortcut8 => Way::Shortcut(7),
            Self::Speak
            | Self::Escape
            | Self::Erase
            | Self::Middle
            | Self::Windows
            | Self::Taskbar
            | Self::Laser
            | Self::Carry
            | Self::Keyboard
            | Self::NextScreen
            | Self::QuickMenu
            | Self::SlowPointer
            | Self::DragLock
            // Not Alt+F4, which on the desktop asks to shut down.
            | Self::CloseWindow
            | Self::SayCommand
            | Self::ReadAloud
            | Self::Nothing => Way::Special,
        }
    }
}

/// The same actions in groups, for picking from. Each is in one of them.
pub const GROUPS: [(&str, &[Does]); 8] = [
    (
        "Helpers",
        &[
            Does::QuickMenu,
            Does::SlowPointer,
            Does::DragLock,
            Does::MagnifyIn,
            Does::MagnifyOut,
            Does::MagnifyOff,
        ],
    ),
    (
        "Basics",
        &[
            Does::Click,
            Does::RightClick,
            Does::MiddleClick,
            Does::Speak,
            Does::SayCommand,
            Does::ReadAloud,
            Does::Enter,
            Does::Escape,
            Does::Erase,
            Does::Tab,
            Does::Middle,
            Does::NextScreen,
            Does::Keyboard,
            Does::Nothing,
        ],
    ),
    (
        "Editing",
        &[
            Does::Copy,
            Does::Cut,
            Does::Paste,
            Does::Undo,
            Does::Redo,
            Does::SelectAll,
            Does::Save,
            Does::ClipboardHistory,
            Does::Emoji,
        ],
    ),
    (
        "Windows",
        &[
            Does::StartMenu,
            Does::Windows,
            Does::Taskbar,
            Does::Desktop,
            Does::Screenshot,
            Does::SnapLeft,
            Does::SnapRight,
            Does::Maximize,
            Does::Minimize,
            Does::Carry,
            Does::Laser,
        ],
    ),
    (
        "System",
        &[
            Does::Search,
            Does::Settings,
            Does::Explorer,
            Does::NewDesktop,
            Does::PreviousDesktop,
            Does::NextDesktop,
            Does::CloseWindow,
        ],
    ),
    (
        "Web",
        &[
            Does::NewTab,
            Does::CloseTab,
            Does::ReopenTab,
            Does::PreviousTab,
            Does::NextTab,
            Does::Refresh,
            Does::Back,
            Does::Forward,
            Does::ZoomIn,
            Does::ZoomOut,
            Does::FullScreen,
        ],
    ),
    (
        "Media",
        &[
            Does::PlayPause,
            Does::PreviousTrack,
            Does::NextTrack,
            Does::VolumeDown,
            Does::VolumeUp,
            Does::Mute,
            Does::VideoFullScreen,
            Does::PreviousSlide,
            Does::NextSlide,
        ],
    ),
    (
        "Yours",
        &[
            Does::Shortcut1,
            Does::Shortcut2,
            Does::Shortcut3,
            Does::Shortcut4,
            Does::Shortcut5,
            Does::Shortcut6,
            Does::Shortcut7,
            Does::Shortcut8,
        ],
    ),
];

/// The quick wheel as it comes, clockwise from the top. What is used most is
/// straight up, down, left and right.
pub const WHEEL: [Does; 8] = [
    Does::Windows,
    Does::Screenshot,
    Does::NextTrack,
    Does::CloseTab,
    Does::PlayPause,
    Does::Mute,
    Does::PreviousTrack,
    Does::Desktop,
];

/// What the buttons do that can be changed. The triggers, L1 and the D-pad
/// always do the same. Each can have a second job for when it is held, which is
/// `Nothing` for one that has none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layout {
    press: [Does; 10],
    hold: [Does; 10],
}

impl Default for Layout {
    fn default() -> Self {
        let press = [
            Does::Click,
            Does::Escape,
            Does::RightClick,
            Does::Speak,
            Does::Enter,
            Does::MiddleClick,
            Does::Middle,
            Does::Screenshot,
            Does::StartMenu,
            Does::QuickMenu,
        ];
        Self { press, hold: [Does::Nothing; 10] }
    }
}

impl Layout {
    /// Buttons for going through web pages.
    #[must_use]
    pub fn for_browsing() -> Self {
        Self::default().with(&[
            (Button::Right, Does::Back),
            (Button::R1, Does::NextTab),
            (Button::Share, Does::CloseTab),
            (Button::Options, Does::Refresh),
        ])
    }

    /// Buttons for reading something long.
    #[must_use]
    pub fn for_reading() -> Self {
        Self::default().with(&[
            (Button::Bottom, Does::NextSlide),
            (Button::Left, Does::PreviousSlide),
            (Button::R1, Does::FullScreen),
        ])
    }

    /// Buttons for giving a talk.
    #[must_use]
    pub fn for_slides() -> Self {
        Self::default().with(&[
            (Button::Bottom, Does::NextSlide),
            (Button::Left, Does::PreviousSlide),
            (Button::R1, Does::Laser),
            (Button::Right, Does::Escape),
        ])
    }

    fn with(mut self, changes: &[(Button, Does)]) -> Self {
        changes.iter().for_each(|(button, does)| self.set(*button, *does));
        self
    }

    /// The buttons that can be changed.
    pub const BUTTONS: [Button; 10] = [
        Button::Bottom,
        Button::Right,
        Button::Left,
        Button::Top,
        Button::R1,
        Button::LeftStick,
        Button::RightStick,
        Button::Share,
        Button::Options,
        // The PS, Xbox or Home button, which every supported controller has.
        Button::Home,
    ];

    /// What a button does. `Nothing` for one that can't be changed.
    #[must_use]
    pub fn of(&self, button: Button) -> Does {
        self.each().find_map(|(b, does)| (b == button).then_some(does)).unwrap_or(Does::Nothing)
    }

    /// Every button that can be changed, and what it does.
    pub fn each(&self) -> impl Iterator<Item = (Button, Does)> {
        Self::BUTTONS.into_iter().zip(self.press)
    }

    /// Every button that can be changed, and its job when it is held.
    pub fn each_held(&self) -> impl Iterator<Item = (Button, Does)> {
        Self::BUTTONS.into_iter().zip(self.hold)
    }

    /// What a button does when it is held. `Nothing` for no second job.
    #[must_use]
    pub fn held(&self, button: Button) -> Does {
        self.each_held().find_map(|(b, does)| (b == button).then_some(does)).unwrap_or(Does::Nothing)
    }

    /// For a video that fills the screen. The right trigger still clicks.
    #[must_use]
    pub fn for_video(self) -> Self {
        self.with(&[
            (Button::Bottom, Does::PlayPause),
            (Button::Left, Does::VideoFullScreen),
            (Button::Right, Does::Escape),
            (Button::R1, Does::NextTrack),
        ])
    }

    /// Gives a button something else to do. Ignores one that can't be
    /// changed.
    pub fn set(&mut self, button: Button, does: Does) {
        put(&mut self.press, button, does);
    }

    /// Gives a button a second job for when it is held, or takes it away with
    /// `Nothing`.
    pub fn set_held(&mut self, button: Button, does: Does) {
        put(&mut self.hold, button, does);
    }
}

fn put(jobs: &mut [Does; 10], button: Button, does: Does) {
    if let Some(place) = Layout::BUTTONS.iter().position(|b| *b == button).and_then(|i| jobs.get_mut(i)) {
        *place = does;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_action_is_in_one_group() {
        for does in Does::ALL {
            let found = GROUPS.iter().flat_map(|(_, all)| all.iter()).filter(|d| **d == does).count();
            assert_eq!(found, 1, "{does:?}");
        }
    }

    #[test]
    fn every_name_finds_its_own_action() {
        for (i, does) in Does::ALL.into_iter().enumerate() {
            assert_eq!(does as usize, i, "{does:?} is in the wrong place of the list");
            assert_eq!(Does::named(&does.name().to_lowercase()), Some(does));
        }
        assert_eq!(Does::Nothing as usize + 1, Does::ALL.len());
        assert_eq!(Does::named("fly"), None);
    }

    #[test]
    fn a_button_gets_what_it_was_given_and_the_others_keep_theirs() {
        let mut layout = Layout::default();
        layout.set(Button::Top, Does::Paste);
        layout.set(Button::L1, Does::Paste);
        assert_eq!(layout.of(Button::Top), Does::Paste);
        assert_eq!(layout.of(Button::L1), Does::Nothing, "this one is not for changing");
        let changed = layout.each().zip(Layout::default().each()).filter(|(a, b)| a != b).count();
        assert_eq!(changed, 1);
    }
}
