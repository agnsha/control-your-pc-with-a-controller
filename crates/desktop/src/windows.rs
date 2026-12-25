//! Everything here talks to Windows.
#![allow(unsafe_code)]

mod events;
mod front;
mod layer;
mod start;
mod tray;

pub use events::{Desktop, Happening, Waker};
pub use front::{Front, Screen, front, screen_at};
pub use layer::Layer;
pub use start::{AlreadyRunning, OnlyOne, documents, open_file, running_programs, say, see_real_pixels};
pub use tray::{Entry, Tray};

/// Text as Windows wants it, with a zero at the end.
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

/// For answers that change nothing, because the app goes on the same way.
const fn either_way(_: windows::core::BOOL) {}
