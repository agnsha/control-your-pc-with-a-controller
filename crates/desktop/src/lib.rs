//! What the app shows on the desktop, and what it hears from Windows.
//!
//! The keyboard and the mode sign float over other windows. They never take
//! the focus and clicks go through them, so the app being typed into never
//! notices them. All of it lives on one thread, which waits for Windows and
//! for the rest of the app at the same time.

mod games;
mod meddlers;
mod voice;
#[cfg(windows)]
mod windows;

pub use games::{is_game, is_video};
pub use meddlers::{is_steam_there, meddler};
pub use voice::{Hears, Listening, Missing, missing};
#[cfg(windows)]
pub use windows::*;
