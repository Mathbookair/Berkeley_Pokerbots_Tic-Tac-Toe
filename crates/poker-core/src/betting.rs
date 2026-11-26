//! Street-local betting rules and lifetime chip commitments.

use crate::{ANTE, CHIPS_PER_BB, SEATS};
use std::ops::RangeInclusive;

pub type Chips = u32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Fold,
    Check,
    Call,
    BetTo(Chips),
    RaiseTo(Chips),
    AllIn,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeatStatus {
    Active,
    Folded,
    AllIn,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LegalActions {
    pub can_check: bool,
    /// Full amount owed, even when the player can only call for less.
    pub to_call: Chips,
    pub call_amount: Chips,
    /// Inclusive range of full opening bets, expressed as this street's total contribution.
    pub bet_to: Option<RangeInclusive<Chips>>,
    /// Inclusive range of full raises, expressed as this street's total contribution.
    pub raise_to: Option<RangeInclusive<Chips>>,
    /// A legal shove can be a short bet, short raise, or all-in call.
    pub all_in_to: Option<Chips>,
}

impl LegalActions {
    pub fn allows(&self, action: Action) -> bool {
        match action {
            Action::Fold => true,
            Action::Check => self.can_check,
            Action::Call => self.call_amount > 0,
            Action::BetTo(amount) => self
                .bet_to
                .as_ref()
                .is_some_and(|range| range.contains(&amount)),
            Action::RaiseTo(amount) => self
                .raise_to
                .as_ref()
                .is_some_and(|range| range.contains(&amount)),
            Action::AllIn => self.all_in_to.is_some(),
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Seat {
    pub stack: Chips,
    pub street: Chips,
    pub total: Chips,
    pub status: SeatStatus,
    last_acted_on: Option<Chips>,
}

pub(crate) struct Betting {
    pub seats: [Seat; SEATS],
    price: Chips,
    full_raise: Chips,
}

impl Betting {
    pub(crate) fn new(stacks: [Chips; SEATS]) -> Self {
        Self {
            seats: stacks.map(|stack| {
                let ante = stack.min(ANTE);
                Seat {
                    stack: stack - ante,
                    street: 0,
                    total: ante,
                    status: if stack == ante {
                        SeatStatus::AllIn
                    } else {
                        SeatStatus::Active
                    },
                    last_acted_on: None,
                }
            }),
            price: 0,
            full_raise: CHIPS_PER_BB,
        }
    }

    pub(crate) fn contenders(&self) -> usize {
        self.seats
            .iter()
            .filter(|seat| seat.status != SeatStatus::Folded)
            .count()
    }

    fn has_active_opponent(&self, seat: usize) -> bool {
        self.seats
            .iter()
            .enumerate()
            .any(|(other, state)| other != seat && state.status == SeatStatus::Active)
    }

    pub(crate) fn needs_action(&self, seat: usize) -> bool {
        let state = &self.seats[seat];
        state.status == SeatStatus::Active
            && (state.street < self.price
                || (state.last_acted_on.is_none() && self.has_active_opponent(seat)))
    }

    pub(crate) fn legal(&self, seat: usize) -> LegalActions {
        let state = &self.seats[seat];
        let to_call = self.price - state.street;
        let max_to = state.street + state.stack;
        // A check before the first wager leaves the player free to raise it.
        let may_increase = max_to > self.price
            && self.has_active_opponent(seat)
            && state
                .last_acted_on
                .is_none_or(|acted_on| acted_on == 0 || self.price - acted_on >= self.full_raise);
        let full_minimum = self.price + self.full_raise;

        LegalActions {
            can_check: to_call == 0,
            to_call,
            call_amount: to_call.min(state.stack),
            bet_to: (may_increase && self.price == 0 && max_to >= full_minimum)
                .then_some(full_minimum..=max_to),
            raise_to: (may_increase && self.price > 0 && max_to >= full_minimum)
                .then_some(full_minimum..=max_to),
            all_in_to: (may_increase || max_to <= self.price).then_some(max_to),
        }
    }

    /// Apply a legal action and return the number of chips it committed.
    pub(crate) fn apply(&mut self, seat: usize, action: Action) -> Chips {
        let state = &mut self.seats[seat];
        let added = match action {
            Action::Fold => {
                state.status = SeatStatus::Folded;
                0
            }
            Action::Check => 0,
            Action::Call => (self.price - state.street).min(state.stack),
            Action::BetTo(amount) | Action::RaiseTo(amount) => amount - state.street,
            Action::AllIn => state.stack,
        };

        state.stack -= added;
        state.street += added;
        state.total += added;
        if state.stack == 0 {
            state.status = SeatStatus::AllIn;
        }
        if state.street > self.price {
            let increase = state.street - self.price;
            if increase >= self.full_raise {
                self.full_raise = increase;
            }
            self.price = state.street;
        }
        state.last_acted_on = Some(self.price);
        added
    }

    pub(crate) fn next_street(&mut self) {
        for seat in &mut self.seats {
            seat.street = 0;
            seat.last_acted_on = None;
        }
        self.price = 0;
        self.full_raise = CHIPS_PER_BB;
    }
}
