//! Seeded local simulation of six-handed Tic Tac Toe poker.

pub mod schedule;
mod simulate;
mod strategies;

pub use simulate::{simulate, Score, SimulationError, HANDS_PER_BLOCK};
pub use strategies::Strategy;
