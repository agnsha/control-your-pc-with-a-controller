//! The only part that talks to controllers.
//!
//! It turns every brand into the same plain [`model::PadRecord`]. Nothing
//! after this point knows or cares which controller is in use.

mod collect;
mod sdl;

pub use sdl::{Reader, ReaderError};
