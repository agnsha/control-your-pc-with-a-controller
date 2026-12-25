//! Decides what every press, tilt and swipe means.
//!
//! The brain has no clock, no chance and no access to Windows. Time comes in
//! with each reading, so the same input always gives the same output.

mod aim;
#[allow(clippy::module_inception)]
mod brain;
mod lock_on;
mod moving;
mod repeat;
mod text;
mod trigger;
mod typist;

pub use brain::{Brain, Decision, Desk, Mode, News, OffReason, Preferences};
pub use text::{Offers, Shift, Slot};
pub use typist::{Method, Output, Typist, View};
