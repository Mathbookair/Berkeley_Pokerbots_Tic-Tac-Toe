//! Local simulation and validation for six-handed Tic Tac Toe poker.

mod bundle;
mod check;
mod process;
pub mod schedule;
mod simulate;
mod strategies;
mod submission;

pub use bundle::{Bundle, BundleError};
pub use check::{check_bot, CheckError};
pub use simulate::{
    practice_roster, simulate, simulate_bots, simulate_tables, simulate_with_block_length, Bot,
    Score, SimulationError, HANDS_PER_BLOCK, MAX_HANDS_PER_BLOCK, PRACTICE_HANDS,
};
pub use strategies::Strategy;
pub use submission::{validate_submission, SubmissionReport};
