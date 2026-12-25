//! The plain data every part of the app agrees on.
//!
//! Nothing here reads a controller, looks at a clock or talks to Windows.

mod action;
mod pad;
pub mod tuning;
mod vector;

pub use action::Action;
pub use pad::{
    Button, ButtonSet, Link, MotionSample, PadAbilities, PadEvent, PadFamily, PadId, PadInfo, PadRecord,
    Touch,
};
pub use vector::{Vec2, Vec3};
