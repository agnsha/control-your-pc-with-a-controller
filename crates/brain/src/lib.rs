//! Decides what every press, tilt and swipe means.
//!
//! The brain has no clock, no chance and no access to Windows. Time comes in
//! with each reading, so the same input always gives the same output.

mod aim;
#[allow(clippy::module_inception)]
mod brain;
mod command;
mod habits;
mod layout;
mod lock_on;
mod meant;
mod moving;
mod repeat;
mod shortcut;
mod text;
mod trigger;
mod typist;

pub use brain::{Brain, Decision, Desk, Mode, News, OffReason, Preferences, Row};
pub use command::{Dictation, Meant, command_hint, dictation, understand};
pub use habits::Habits;
pub use layout::{Does, GROUPS, Layout, WHEEL};
pub use shortcut::{Chord, Shortcut};
pub use text::{Offers, Shift, Slot};
pub use typist::{Method, Output, Typist, View};
