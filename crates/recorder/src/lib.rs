//! Controller readings as text, to play them back.
//!
//! A recording is plain text, one reading a line, so two can be compared.
//! It holds what the hands did, not what was typed.

mod format;

pub use format::{BadRecording, Entry, read, write};
