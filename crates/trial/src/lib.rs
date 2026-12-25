//! The typing test: which ways to compare, in what order, and what the
//! numbers say.
//!
//! No screen, no controller and no clock here. Times come in with the input.

mod attempt;
mod order;
mod phrases;
mod results;

pub use attempt::{Attempt, Tally};
pub use order::{WAYS, code, daily_order, name, works_on};
pub use phrases::{Phrases, count as phrase_count};
pub use results::{BadResults, Row, Standing, Verdict, day_for, read_rows, standings, verdict, write_row};
