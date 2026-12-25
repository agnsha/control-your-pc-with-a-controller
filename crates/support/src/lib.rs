//! What both apps need and no other part should care about: files, threads
//! and where readings come from.

mod flip;
mod folder;
mod guessing;
mod log;
mod newest;
mod source;

pub use flip::Flip;
pub use folder::{replace_file, usual_folder, writable_folder, write_crash_reports_to};
pub use guessing::Guessing;
pub use log::Log;
pub use newest::Newest;
pub use source::{Replay, Source};
