//! Finds the buttons, links, text boxes and lists on the screen.
//!
//! Windows programs describe their contents for screen readers. This part
//! asks for that description, so nothing has to be guessed from pictures.
//! Asking can be slow, so it happens on a thread of its own and never holds
//! up the controller. Programs that describe nothing give no targets, and
//! there the stick simply moves the pointer.

mod board;
mod judge;
mod likely;
#[cfg(windows)]
mod look;
mod own;
mod sort;
mod when;

pub use board::{Board, Finder, Look};
pub use judge::{Can, Control, Thing, usable};
pub use likely::judge as judge_looks;
#[cfg(windows)]
pub use look::WindowsLook;
pub use own::OwnWindow;
pub use sort::{Found, Frame, tidy, worth_looking};
pub use when::When;
