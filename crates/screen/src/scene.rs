//! What can be on screen. Plain descriptions, with no drawing in them.

use brain::View;
use model::{Button, PadFamily};

/// The page on show.
#[derive(Clone, Debug, PartialEq)]
pub enum Scene {
    /// A few lines, such as "connect a controller".
    Message(Message),
    /// A list to pick from.
    Menu(Menu),
    /// The keyboard and the phrase to copy.
    Typing(Box<TypingPage>),
    /// How one round went.
    Score(Score),
    /// How all ways compare.
    Table(Table),
}

/// A page with a few lines of text.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Message {
    /// The heading.
    pub title: String,
    /// Paragraphs. Long ones are wrapped.
    pub lines: Vec<String>,
    /// What the buttons do.
    pub hint: String,
    /// How far along something is, 0 to 1.
    pub progress: Option<f32>,
}

/// A list with one line in focus.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Menu {
    /// The heading.
    pub title: String,
    /// A line under it, such as the controller in use.
    pub subtitle: String,
    /// The lines.
    pub rows: Vec<MenuRow>,
    /// Which line is in focus.
    pub focus: usize,
    /// What the buttons do.
    pub hint: String,
    /// Something the person should know.
    pub notice: Option<String>,
}

/// One line of a [`Menu`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MenuRow {
    /// Starts a new group with this heading.
    pub heading: Option<String>,
    /// The name of the line.
    pub label: String,
    /// A few words about it.
    pub detail: String,
    /// A setting that left and right change.
    pub value: Option<String>,
    /// Lines that can't be used are dimmed.
    pub enabled: bool,
}

/// The typing page.
#[derive(Clone, Debug, PartialEq)]
pub struct TypingPage {
    /// How the person is typing.
    pub way: String,
    /// Such as "Warm-up 1 of 2".
    pub stage: String,
    /// How much of the round is done, 0 to 1.
    pub progress: f32,
    /// The phrase to copy.
    pub wanted: String,
    /// What is typed so far.
    pub typed: String,
    /// The keyboard.
    pub view: View,
    /// Names of this controller's buttons.
    pub names: ButtonNames,
    /// Offer the three guesses. Off when the D-pad is used for moving.
    pub picks: bool,
}

/// The result of one round.
#[derive(Clone, Debug, PartialEq)]
pub struct Score {
    /// How the person typed.
    pub title: String,
    /// Words a minute.
    pub speed: f32,
    /// More numbers.
    pub lines: Vec<ScoreLine>,
    /// A question with answers 1 to 5, and the one in focus.
    pub rate: Option<u8>,
    /// What the buttons do.
    pub hint: String,
}

/// One number on the [`Score`] page.
#[derive(Clone, Debug, PartialEq)]
pub struct ScoreLine {
    /// What it is.
    pub label: String,
    /// The number.
    pub value: String,
}

/// How the ways compare.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Table {
    /// The heading.
    pub title: String,
    /// What the numbers say.
    pub verdict: String,
    /// One line for each way, fastest first.
    pub rows: Vec<TableRow>,
    /// The speed to beat.
    pub mark: f32,
    /// What the buttons do.
    pub hint: String,
}

/// One line of a [`Table`].
#[derive(Clone, Debug, PartialEq)]
pub struct TableRow {
    /// The way of typing.
    pub name: String,
    /// Words a minute.
    pub speed: f32,
    /// More about it.
    pub detail: String,
}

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
