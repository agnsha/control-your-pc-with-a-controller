//! The only part that types, clicks and moves the pointer.
//!
//! It carries out what the brain decided and nothing else. It always knows
//! which keys are down, and lets go of them when it ends for any reason.

mod send;
#[cfg(windows)]
mod windows;

pub use send::{Outlet, Sender, Stroke};
#[cfg(windows)]
pub use windows::WindowsOutlet;
