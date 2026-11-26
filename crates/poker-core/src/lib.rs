//! Synchronous six-handed Tic Tac Toe poker rules. Supply an ordered deck to play a hand.

mod betting;
mod board;
mod cards;
mod evaluate;
mod hand;
mod pots;

pub use betting::{Action, Chips, LegalActions, SeatStatus};
pub use board::{Street, WINNING_LINES};
pub use cards::{Card, CardParseError, Deck, Rank, Suit};
pub use evaluate::{best_tic_tac_toe_hand, HandCategory, HandStrength};
pub use hand::{ActionError, Decision, Hand, HandError, HandResult, HistoryEntry, SeatView};
pub use pots::{PotAward, UncalledReturn};

pub const SEATS: usize = 6;
pub const CHIPS_PER_BB: Chips = 100;
pub const STARTING_STACK: Chips = 100 * CHIPS_PER_BB;
pub const ANTE: Chips = 2 * CHIPS_PER_BB;
