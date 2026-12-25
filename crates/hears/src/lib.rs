//! Types what is said, on this PC: the microphone, whisper.cpp and the one
//! download it needs. The audio stays in memory and is never written down.

#[cfg(windows)]
mod ears;
#[cfg(windows)]
mod engine;
#[cfg(windows)]
mod get;
#[cfg(windows)]
mod mic;
mod round;
mod text;

#[cfg(windows)]
pub use ears::{Ears, Event, Outcome};
#[cfg(windows)]
pub use engine::Model;
#[cfg(windows)]
pub use get::{Download, Progress, model_file};
pub use round::{Phase, Round, Step};
pub use text::{clean, loudness, trimmed};
