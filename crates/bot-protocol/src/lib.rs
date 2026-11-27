//! Versioned JSON Lines messages and explicit projections of the poker engine.

use poker_core::{self as core, Chips, SEATS, STARTING_STACK};
use serde::{Deserialize, Serialize};

pub const VERSION: u32 = 1;
pub const MAX_LINE_BYTES: usize = 1024 * 1024;

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum EngineMessage {
    Hello {
        protocol_version: u32,
        entrant: usize,
        seat: usize,
    },
    RequestAction {
        request_id: u64,
        deadline_ms: u32,
        context: Box<Context>,
        legal: Legal,
    },
    HandResult {
        hand: u32,
        net_chips: i64,
        public: Box<PublicResult>,
    },
    Goodbye,
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum BotMessage {
    Ready { protocol_version: u32 },
    Action { request_id: u64, action: Action },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "amount", rename_all = "snake_case")]
pub enum Action {
    Fold,
    Check,
    Call,
    BetTo(Chips),
    RaiseTo(Chips),
    AllIn,
}

impl From<core::Action> for Action {
    fn from(action: core::Action) -> Self {
        match action {
            core::Action::Fold => Self::Fold,
            core::Action::Check => Self::Check,
            core::Action::Call => Self::Call,
            core::Action::BetTo(amount) => Self::BetTo(amount),
            core::Action::RaiseTo(amount) => Self::RaiseTo(amount),
            core::Action::AllIn => Self::AllIn,
        }
    }
}

impl From<Action> for core::Action {
    fn from(action: Action) -> Self {
        match action {
            Action::Fold => Self::Fold,
            Action::Check => Self::Check,
            Action::Call => Self::Call,
            Action::BetTo(amount) => Self::BetTo(amount),
            Action::RaiseTo(amount) => Self::RaiseTo(amount),
            Action::AllIn => Self::AllIn,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Street {
    Flop,
    Turn,
    River,
}

impl From<core::Street> for Street {
    fn from(street: core::Street) -> Self {
        match street {
            core::Street::Flop => Self::Flop,
            core::Street::Turn => Self::Turn,
            core::Street::River => Self::River,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SeatStatus {
    Active,
    Folded,
    AllIn,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Context {
    pub hand: u32,
    pub seat: usize,
    pub button: usize,
    pub street: Street,
    pub hole_cards: [String; 4],
    pub board: [Option<String>; 9],
    pub seats: [Seat; SEATS],
    pub history: Vec<History>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Seat {
    pub stack: Chips,
    pub committed_street: Chips,
    pub committed_total: Chips,
    pub status: SeatStatus,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct History {
    pub street: Street,
    pub seat: usize,
    pub action: Action,
    pub chips_added: Chips,
}

impl From<core::HistoryEntry> for History {
    fn from(entry: core::HistoryEntry) -> Self {
        Self {
            street: entry.street.into(),
            seat: entry.seat,
            action: entry.action.into(),
            chips_added: entry.chips_added,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bounds {
    pub min: Chips,
    pub max: Chips,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Legal {
    pub can_fold: bool,
    pub can_check: bool,
    pub to_call: Chips,
    pub call_amount: Chips,
    pub bet_to: Option<Bounds>,
    pub raise_to: Option<Bounds>,
    pub all_in_to: Option<Chips>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PublicResult {
    pub board: [Option<String>; 9],
    pub went_to_showdown: bool,
    pub uncalled: Option<Award>,
    pub pots: Vec<Pot>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pot {
    pub amount: Chips,
    pub eligible: Vec<usize>,
    pub winners: Vec<Award>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Award {
    pub seat: usize,
    pub amount: Chips,
}

impl From<&core::HandResult> for PublicResult {
    fn from(result: &core::HandResult) -> Self {
        Self {
            board: result.board.map(|card| card.map(|card| card.to_string())),
            went_to_showdown: result.went_to_showdown,
            uncalled: result.uncalled.map(|award| Award {
                seat: award.seat,
                amount: award.amount,
            }),
            pots: result
                .pots
                .iter()
                .map(|pot| Pot {
                    amount: pot.amount,
                    eligible: pot.eligible.clone(),
                    winners: pot
                        .winners
                        .iter()
                        .map(|&(seat, amount)| Award { seat, amount })
                        .collect(),
                })
                .collect(),
        }
    }
}

impl EngineMessage {
    pub fn request(
        hand: u32,
        request_id: u64,
        deadline_ms: u32,
        decision: &core::Decision<'_>,
    ) -> Self {
        let context = Context {
            hand,
            seat: decision.seat,
            button: decision.button,
            street: decision.street.into(),
            hole_cards: decision.hole_cards.map(|card| card.to_string()),
            board: decision.board.map(|card| card.map(|card| card.to_string())),
            seats: decision.seats.map(|seat| Seat {
                stack: seat.stack,
                committed_street: seat.committed_street,
                committed_total: seat.committed_total,
                status: match seat.status {
                    core::SeatStatus::Active => SeatStatus::Active,
                    core::SeatStatus::Folded => SeatStatus::Folded,
                    core::SeatStatus::AllIn => SeatStatus::AllIn,
                },
            }),
            history: decision
                .history
                .iter()
                .copied()
                .map(History::from)
                .collect(),
        };
        let bounds = |range: &std::ops::RangeInclusive<Chips>| Bounds {
            min: *range.start(),
            max: *range.end(),
        };
        let legal = Legal {
            can_fold: true,
            can_check: decision.legal.can_check,
            to_call: decision.legal.to_call,
            call_amount: decision.legal.call_amount,
            bet_to: decision.legal.bet_to.as_ref().map(bounds),
            raise_to: decision.legal.raise_to.as_ref().map(bounds),
            all_in_to: decision.legal.all_in_to,
        };
        Self::RequestAction {
            request_id,
            deadline_ms,
            context: Box::new(context),
            legal,
        }
    }

    pub fn result(hand: u32, seat: usize, result: &core::HandResult) -> Self {
        Self::HandResult {
            hand,
            net_chips: i64::from(result.stacks[seat]) - i64::from(STARTING_STACK),
            public: Box::new(result.into()),
        }
    }
}
