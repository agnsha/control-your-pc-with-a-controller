//! Saves controller readings and plays them back, for tests.
//!
//! A recording is plain text, one reading a line, so two can be compared.
//! It holds what the hands did, not what was typed. Recording is off unless
//! the person switches it on, and the file stays on the PC.

mod format;
mod saver;

pub use format::{BadRecording, Entry, read, write};
pub use saver::{Recorder, Stopped};
