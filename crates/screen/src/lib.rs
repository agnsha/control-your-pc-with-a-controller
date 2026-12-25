//! Draws the window.
//!
//! It gets a finished description of what to show and turns it into a
//! picture in memory. It decides nothing and knows no controller.

mod canvas;
mod floating;
mod keyboard;
mod pages;
mod scene;
mod theme;

pub use canvas::Canvas;
pub use floating::{Floating, Mood};
pub use keyboard::draw_keyboard;
pub use pages::Painter;
pub use scene::{ButtonNames, Menu, MenuRow, Message, Scene, Score, ScoreLine, Table, TableRow, TypingPage};

/// The size every page is laid out for. Other windows scale it to fit.
pub const PAGE: (f32, f32) = (1200.0, 760.0);
