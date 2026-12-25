//! Draws the window and what floats over the desktop.
//!
//! It gets plain facts and turns them into a picture in memory. It decides
//! nothing about the PC and knows no controller.

mod canvas;
mod facts;
mod floating;
mod guide;
mod keyboard;
mod letters;
mod motion;
mod names;
mod pad;
mod pages;
mod practice;
mod raster;
mod sheets;
mod theme;
mod ui;
mod window;

pub use canvas::Canvas;
pub use facts::{Facts, Learned, Look, Notice, ReadyMade, Shown, Slide, Switch, VoiceModel, Want, WayOut};
pub use floating::{AROUND, Float, Floating, LINE_ROOM, MENU_ROWS, MenuItem, MenuView, Mood};
pub use names::ButtonNames;
pub use ui::Input;
pub use window::{Page, Sheet, WINDOW, Window};
