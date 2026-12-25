//! The plain data every part of the app agrees on.
//!
//! Nothing here reads a controller, looks at a clock or talks to Windows.

mod action;
mod edit;
mod pad;
mod target;
pub mod tuning;
mod vector;

/// Marks what this app sends, so it can tell its own strokes from others.
pub const FROM_THIS_APP: usize = 0x5041_4431;

pub use action::{Action, Feel, MenuStep, PcKey};
pub use edit::TextEdit;
pub use pad::{
    Button, ButtonSet, Link, MotionSample, PadAbilities, PadEvent, PadFamily, PadId, PadInfo, PadRecord,
    Touch,
};
pub use target::{Area, Target, TargetKind};
pub use vector::{Vec2, Vec3};
