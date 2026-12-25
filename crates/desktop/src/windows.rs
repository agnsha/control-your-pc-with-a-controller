//! Everything here talks to Windows.
#![allow(unsafe_code)]

mod apps;
mod clipboard;
mod events;
mod front;
mod layer;
mod others;
mod panel;
mod reader;
mod registry;
mod start;
mod tray;
mod voice;

pub use apps::start_menu_apps;
use events::note;
pub use events::{Desktop, Happening, Waker, show_the_other};
pub use front::{Front, Screen, front, screen_after, screen_at};
pub use layer::{Layer, wait_for_picture};
pub use others::{go_to_window, open_windows};
pub use panel::{PanelKey, PanelWindow, TextBox, Used};
pub use reader::Reader;
pub use registry::{start_with_windows, starts_with_windows};
pub use start::{
    AlreadyRunning, OnlyOne, SettingsPage, Taste, documents, open_file, open_settings, running_programs, say,
    see_real_pixels, taste, today,
};
pub use tray::{Entry, Tray};
pub use voice::{speech_misses, who_listens};

/// Text as Windows wants it, with a zero at the end.
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

/// For answers that change nothing, because the app goes on the same way.
const fn either_way(_: windows::core::BOOL) {}
