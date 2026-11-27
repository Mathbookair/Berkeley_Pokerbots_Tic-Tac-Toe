//! Local simulation and validation for six-handed Tic Tac Toe poker.

mod bundle;
mod check;
mod process;
pub mod schedule;
mod simulate;
mod strategies;

pub use bundle::{Bundle, BundleError};
pub use check::{check_bot, CheckError};
pub use simulate::{
    simulate, simulate_bots, simulate_tables, Bot, Score, SimulationError, HANDS_PER_BLOCK,
};
pub use strategies::Strategy;
