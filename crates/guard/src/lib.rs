//! Watches over the app from a process of its own.
//!
//! The app says every moment which keys it holds. When it goes quiet or
//! dies, this process lets go of them, so no key or mouse button can stay
//! stuck. After a crash it starts the app again, once.

mod beat;
mod watch;

pub use beat::{Heart, farewell};
pub use watch::{Ending, FRESH, Heard, Next, judge, watch};
