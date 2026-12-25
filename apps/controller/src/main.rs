//! Uses the whole PC with a game controller.
//!
//! The program that is started first is only the guard. It starts the app
//! itself as a second process, listens to it, and lets go of held keys if it
//! crashes.
#![cfg_attr(windows, windows_subsystem = "windows")]
// Elsewhere the parts can be tested, but there is no desktop to use them on.
#![cfg_attr(not(windows), allow(dead_code))]

mod files;
mod input;
mod menu;
mod panel;
mod session;
mod settings;
mod troubles;
#[cfg(windows)]
mod windows;

#[cfg(windows)]
fn main() -> std::process::ExitCode {
    windows::main()
}

#[cfg(not(windows))]
fn main() {
    eprintln!("This app is for Windows. Everything but the desktop part can be tested here.");
}
