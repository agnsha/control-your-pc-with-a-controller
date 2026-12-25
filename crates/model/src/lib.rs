//! The plain data every part of the app agrees on.
//!
//! Nothing here reads a controller, looks at a clock or talks to Windows.

mod action;
mod edit;
mod pad;
mod target;
pub mod tuning;
mod vector;

pub use action::{Action, Feel, PcKey};
pub use edit::TextEdit;
pub use pad::{
    Button, ButtonSet, Link, MotionSample, PadAbilities, PadEvent, PadFamily, PadId, PadInfo, PadRecord,
    Touch,
};
pub use target::{Area, Target, TargetKind};
pub use vector::{Vec2, Vec3};
