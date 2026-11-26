use crate::schedule::{Schedule, ScheduleError};
use crate::Strategy;
use poker_core::{
    ActionError, Card, Chips, Deck, Hand, HandError, CHIPS_PER_BB, SEATS, STARTING_STACK,
};
use rand::{rngs::StdRng, seq::SliceRandom, Rng, SeedableRng};
use std::cmp::Reverse;

pub const HANDS_PER_BLOCK: usize = 120;

#[derive(Debug, PartialEq, Eq)]
pub struct Score {
    pub entrant: usize,
    pub strategy: Strategy,
    pub hands: u64,
    pub net_chips: i64,
}

impl Score {
    pub fn bb_per_100(&self) -> f64 {
        100.0 * self.net_chips as f64 / (f64::from(CHIPS_PER_BB) * self.hands as f64)
    }
}

#[derive(Debug, thiserror::Error)]
pub enum SimulationError {
    #[error(transparent)]
    Schedule(#[from] ScheduleError),
    #[error(transparent)]
    Hand(#[from] HandError),
    #[error("built-in strategy failure: {0}")]
    Strategy(#[from] ActionError),
}

pub fn simulate(
    strategies: &[Strategy],
    blocks: u32,
    seed: u64,
) -> Result<Vec<Score>, SimulationError> {
    let mut master = StdRng::seed_from_u64(seed);
    let schedule = Schedule::new(strategies.len(), blocks, master.random())?;
    let mut deals = StdRng::seed_from_u64(master.random());
    let mut scores: Vec<_> = strategies
        .iter()
        .enumerate()
        .map(|(entrant, &strategy)| Score {
            entrant,
            strategy,
            hands: 0,
            net_chips: 0,
        })
        .collect();

    for block in schedule {
        for table in block.tables {
            for hand in 0..HANDS_PER_BLOCK {
                let stacks = play_hand(
                    deal_hand(&mut deals, hand % SEATS)?,
                    table.map(|id| strategies[id]),
                )?;
                for (entrant, stack) in table.into_iter().zip(stacks) {
                    scores[entrant].hands += 1;
                    scores[entrant].net_chips += i64::from(stack) - i64::from(STARTING_STACK);
                }
            }
        }
    }
    // Every entrant plays the same number of hands, so exact chip totals give the score order.
    scores.sort_by_key(|score| (Reverse(score.net_chips), score.entrant));
    Ok(scores)
}

fn deal_hand(rng: &mut StdRng, button: usize) -> Result<Hand, HandError> {
    let mut cards = Card::all();
    cards.shuffle(rng);
    let deck = Deck::from_cards(cards).expect("shuffling a full deck preserves unique cards");
    Hand::start(deck, button)
}

fn play_hand(mut hand: Hand, table: [Strategy; SEATS]) -> Result<[Chips; SEATS], ActionError> {
    while let Some(decision) = hand.decision() {
        let seat = decision.seat;
        let action = table[seat].act(&decision);
        hand.apply(seat, action)?;
    }
    Ok(hand
        .result()
        .expect("a hand without an actor is complete")
        .stacks)
}

#[cfg(test)]
mod tests {
    use super::*;
    use poker_core::ANTE;

    #[test]
    fn next_hand_resets_winners_and_busted_players() {
        let mut rng = StdRng::seed_from_u64(12);
        let stacks = play_hand(deal_hand(&mut rng, 0).unwrap(), [Strategy::Raise; SEATS]).unwrap();
        assert!(stacks.contains(&0));
        assert!(stacks.iter().any(|&stack| stack > STARTING_STACK));

        let next = deal_hand(&mut rng, 1).unwrap();
        let decision = next.decision().unwrap();
        assert_eq!(decision.seat, 2);
        assert_eq!(decision.button, 1);
        for seat in decision.seats {
            assert_eq!(seat.stack, STARTING_STACK - ANTE);
            assert_eq!(seat.committed_total, ANTE);
            assert_eq!(seat.committed_street, 0);
        }
    }
}
