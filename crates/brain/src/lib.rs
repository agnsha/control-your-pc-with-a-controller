//! Decides what every press, tilt and swipe means.
//!
//! The brain has no clock, no chance and no access to Windows. Time comes in
//! with each reading, so the same input always gives the same output.

mod aim;
mod text;
mod trigger;
mod typist;

pub use text::{Offers, Shift, Slot};
pub use typist::{Method, Output, Typist, View};
