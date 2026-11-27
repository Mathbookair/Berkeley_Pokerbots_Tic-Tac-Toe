use crate::process::{Fault, LaunchError, Process};
use crate::schedule::{Schedule, ScheduleError};
use crate::{Bundle, Strategy};
use bot_protocol::{History, PublicResult};
use futures_util::{future::join_all, stream, StreamExt};
use poker_core::{
    Action, ActionError, Card, Decision, Deck, Hand, HandError, HandResult, CHIPS_PER_BB, SEATS,
    STARTING_STACK,
};
use rand::{rngs::StdRng, seq::SliceRandom, Rng, SeedableRng};
use serde::Serialize;
use std::cmp::Reverse;
use std::fmt::Display;
use std::io::{self, Write};
use std::num::NonZeroUsize;

pub const HANDS_PER_BLOCK: usize = 120;

pub enum Bot {
    BuiltIn(Strategy),
    Bundle(Bundle),
}

impl Bot {
    fn label(&self) -> String {
        match self {
            Self::BuiltIn(strategy) => strategy.name().into(),
            Self::Bundle(bundle) => bundle.to_string(),
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Score<S = Strategy> {
    pub entrant: usize,
    pub strategy: S,
    pub hands: u64,
    pub net_chips: i64,
    pub substitutions: u64,
    pub first_fault: Option<String>,
}

impl<S> Score<S> {
    pub fn bb_per_100(&self) -> f64 {
        100.0 * self.net_chips as f64 / (f64::from(CHIPS_PER_BB) * self.hands as f64)
    }

    fn with_strategy<T>(self, strategy: T) -> Score<T> {
        Score {
            entrant: self.entrant,
            strategy,
            hands: self.hands,
            net_chips: self.net_chips,
            substitutions: self.substitutions,
            first_fault: self.first_fault,
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum SimulationError {
    #[error(transparent)]
    Schedule(#[from] ScheduleError),
    #[error(transparent)]
    Hand(#[from] HandError),
    #[error("simulation produced an invalid action: {0}")]
    Strategy(#[from] ActionError),
    #[error("entrant {entrant} ({bot}) could not be launched: {source}")]
    Launch {
        entrant: usize,
        bot: String,
        source: Box<LaunchError>,
    },
    #[error("could not write hand log: {0}")]
    Log(#[from] serde_json::Error),
    #[error("could not write hand log: {0}")]
    LogIo(io::Error),
}

pub fn simulate(
    strategies: &[Strategy],
    blocks: u32,
    seed: u64,
) -> Result<Vec<Score>, SimulationError> {
    let bots: Vec<_> = strategies.iter().copied().map(Bot::BuiltIn).collect();
    let scores = futures_executor::block_on(simulate_bots(&bots, blocks, seed, None));
    Ok(scores?
        .into_iter()
        .map(|score| {
            let strategy = strategies[score.entrant];
            score.with_strategy(strategy)
        })
        .collect())
}

#[derive(Serialize)]
struct HandLog {
    block: usize,
    table: usize,
    hand: u32,
    button: usize,
    entrants: [usize; SEATS],
    history: Vec<History>,
    substitutions: Vec<Substitution>,
    stacks: [u32; SEATS],
    public: PublicResult,
}

#[derive(Serialize)]
struct Substitution {
    /// One-based index into this hand's action history.
    action_number: usize,
    seat: usize,
    entrant: usize,
}

#[derive(Default)]
struct SeatStats {
    net_chips: i64,
    substitutions: u64,
    first_fault: Option<String>,
}

impl SeatStats {
    fn record_fault(&mut self, location: impl Display, fault: Fault) {
        self.first_fault.get_or_insert_with(|| {
            let message: String = fault.to_string().chars().take(512).collect();
            format!("{location}: {message}")
        });
    }
}

struct TableResult {
    roster: [usize; SEATS],
    seats: [SeatStats; SEATS],
    hands: Vec<HandLog>,
}

enum Player {
    BuiltIn(Strategy),
    External(Box<Process>),
}

impl Player {
    async fn ready(&mut self, entrant: usize, seat: usize) -> Result<(), Fault> {
        if let Self::External(process) = self {
            if let Err(fault) = process.ready(entrant, seat).await {
                process.disable();
                return Err(fault);
            }
        }
        Ok(())
    }

    async fn shutdown(&mut self) {
        if let Self::External(process) = self {
            process.shutdown().await;
        }
    }

    async fn act(&mut self, hand: u32, decision: &Decision<'_>, score: &mut SeatStats) -> Action {
        let process = match self {
            Self::BuiltIn(strategy) => return strategy.act(decision),
            Self::External(process) => process,
        };
        if process.active() {
            match process.action(hand, decision).await {
                Ok(action) => return action,
                Err(fault) => {
                    if fault.ends_session() {
                        process.disable();
                    }
                    score.record_fault(
                        format_args!(
                            "hand {hand}, {:?}, action {}",
                            decision.street,
                            decision.history.len() + 1
                        ),
                        fault,
                    );
                }
            }
        }
        score.substitutions += 1;
        if decision.legal.can_check {
            Action::Check
        } else {
            Action::Fold
        }
    }

    async fn notify(&mut self, hand: u32, seat: usize, result: &HandResult, score: &mut SeatStats) {
        if let Self::External(process) = self {
            if process.active() {
                if let Err(fault) = process.hand_result(hand, seat, result).await {
                    score.record_fault(format_args!("after hand {hand}"), fault);
                    process.disable();
                }
            }
        }
    }
}

pub async fn simulate_bots(
    bots: &[Bot],
    blocks: u32,
    seed: u64,
    log: Option<&mut dyn Write>,
) -> Result<Vec<Score<String>>, SimulationError> {
    simulate_tables(bots, blocks, seed, NonZeroUsize::MIN, log).await
}

/// Run at most `jobs` independent tables at once. Complete each block before reseating.
pub async fn simulate_tables(
    bots: &[Bot],
    blocks: u32,
    seed: u64,
    jobs: NonZeroUsize,
    mut log: Option<&mut dyn Write>,
) -> Result<Vec<Score<String>>, SimulationError> {
    let mut master = StdRng::seed_from_u64(seed);
    let schedule = Schedule::new(bots.len(), blocks, master.random())?;
    let mut deals = StdRng::seed_from_u64(master.random());
    let mut scores: Vec<_> = bots
        .iter()
        .enumerate()
        .map(|(entrant, bot)| Score {
            entrant,
            strategy: bot.label(),
            hands: 0,
            net_chips: 0,
            substitutions: 0,
            first_fault: None,
        })
        .collect();

    let record_hands = log.is_some();
    for (block_index, block) in schedule.enumerate() {
        // Deal in schedule order before letting the table futures advance independently.
        // Buffered results also keep score updates and public logs in schedule order.
        let tables = block
            .tables
            .into_iter()
            .enumerate()
            .map(|(table_index, roster)| {
                let decks = (0..HANDS_PER_BLOCK)
                    .map(|_| shuffled_deck(&mut deals))
                    .collect();
                let location = (block_index + 1, table_index + 1);
                play_table(bots, roster, decks, location, record_hands)
            });
        let mut active = stream::iter(tables).buffered(jobs.get());
        while let Some(result) = active.next().await {
            let TableResult {
                roster,
                seats,
                hands,
            } = result?;
            for (entrant, seat) in roster.into_iter().zip(seats) {
                let score = &mut scores[entrant];
                score.hands += HANDS_PER_BLOCK as u64;
                score.net_chips += seat.net_chips;
                score.substitutions += seat.substitutions;
                if score.first_fault.is_none() {
                    score.first_fault = seat.first_fault;
                }
            }
            if let Some(output) = log.as_mut() {
                for hand in hands {
                    serde_json::to_writer(&mut **output, &hand)?;
                    output.write_all(b"\n").map_err(SimulationError::LogIo)?;
                }
            }
        }
        // A fully built-in block may never wait on I/O.
        tokio::task::yield_now().await;
    }
    scores.sort_by_key(|score| (Reverse(score.net_chips), score.entrant));
    Ok(scores)
}

async fn play_table(
    bots: &[Bot],
    roster: [usize; SEATS],
    decks: Vec<Deck>,
    location: (usize, usize),
    record_hands: bool,
) -> Result<TableResult, SimulationError> {
    let (block, table) = location;
    let mut seats: [SeatStats; SEATS] = std::array::from_fn(|_| SeatStats::default());
    let mut players = Vec::with_capacity(SEATS);
    for entrant in roster {
        let player = match &bots[entrant] {
            Bot::BuiltIn(strategy) => Player::BuiltIn(*strategy),
            Bot::Bundle(bundle) => {
                let process = Process::start(bundle).map_err(|source| SimulationError::Launch {
                    entrant: entrant + 1,
                    bot: bundle.to_string(),
                    source: Box::new(source),
                })?;
                Player::External(Box::new(process))
            }
        };
        players.push(player);
    }
    let readiness = join_all(
        players
            .iter_mut()
            .enumerate()
            .map(|(seat, player)| player.ready(roster[seat] + 1, seat)),
    )
    .await;
    for (seat, result) in seats.iter_mut().zip(readiness) {
        if let Err(fault) = result {
            seat.record_fault("handshake", fault);
        }
    }

    let mut records = Vec::new();
    for (index, deck) in decks.into_iter().enumerate() {
        let button = index % SEATS;
        let hand_number = (index + 1) as u32;
        let mut hand = Hand::start(deck, button)?;
        let mut substitutions = Vec::new();
        while let Some(decision) = hand.decision() {
            let seat = decision.seat;
            let score = &mut seats[seat];
            let prior_substitutions = score.substitutions;
            let action = players[seat].act(hand_number, &decision, score).await;
            if record_hands && score.substitutions != prior_substitutions {
                substitutions.push(Substitution {
                    action_number: decision.history.len() + 1,
                    seat,
                    entrant: roster[seat] + 1,
                });
            }
            hand.apply(seat, action)?;
        }

        let result = hand.result().expect("a hand without an actor is complete");
        for (seat, score) in seats.iter_mut().enumerate() {
            score.net_chips += i64::from(result.stacks[seat]) - i64::from(STARTING_STACK);
            players[seat].notify(hand_number, seat, result, score).await;
        }
        if record_hands {
            records.push(HandLog {
                block,
                table,
                hand: hand_number,
                button,
                entrants: roster.map(|id| id + 1),
                history: hand.history().iter().copied().map(History::from).collect(),
                substitutions,
                stacks: result.stacks,
                public: result.into(),
            });
        }
    }
    join_all(players.iter_mut().map(Player::shutdown)).await;
    for (seat, player) in seats.iter_mut().zip(&players) {
        if let (Some(fault), Player::External(process)) = (&mut seat.first_fault, player) {
            *fault = format!("block {block}, table {table}, {fault}");
            let tail = process.stderr_tail();
            if !tail.is_empty() {
                fault.push_str("\nstderr: ");
                fault.push_str(&tail);
            }
        }
    }
    Ok(TableResult {
        roster,
        seats,
        hands: records,
    })
}

fn shuffled_deck(rng: &mut StdRng) -> Deck {
    let mut cards = Card::all();
    cards.shuffle(rng);
    Deck::from_cards(cards).expect("shuffling a full deck preserves unique cards")
}

#[cfg(test)]
mod tests {
    use super::*;
    use poker_core::ANTE;

    #[test]
    fn next_hand_resets_winners_and_busted_players() {
        let mut rng = StdRng::seed_from_u64(12);
        let mut hand = Hand::start(shuffled_deck(&mut rng), 0).unwrap();
        while let Some(decision) = hand.decision() {
            hand.apply(decision.seat, Strategy::Raise.act(&decision))
                .unwrap();
        }
        let stacks = hand.result().unwrap().stacks;
        assert!(stacks.contains(&0));
        assert!(stacks.iter().any(|&stack| stack > STARTING_STACK));

        let next = Hand::start(shuffled_deck(&mut rng), 1).unwrap();
        let decision = next.decision().unwrap();
        assert_eq!(decision.seat, 2);
        assert_eq!(decision.button, 1);
        for seat in decision.seats {
            assert_eq!(seat.stack, STARTING_STACK - ANTE);
            assert_eq!(seat.committed_total, ANTE);
            assert_eq!(seat.committed_street, 0);
        }
    }

    #[test]
    fn varied_legal_play_terminates_and_conserves_chips() {
        let mut rng = StdRng::seed_from_u64(617);
        for hand_number in 0..2_000 {
            let mut hand = Hand::start(shuffled_deck(&mut rng), hand_number % SEATS).unwrap();
            let mut actions = 0;
            while let Some(decision) = hand.decision() {
                let legal = &decision.legal;
                let mut choices = vec![Action::Fold];
                if legal.can_check {
                    choices.push(Action::Check);
                }
                if legal.call_amount > 0 {
                    choices.push(Action::Call);
                }
                if legal.all_in_to.is_some() {
                    choices.push(Action::AllIn);
                }
                if let Some(range) = &legal.bet_to {
                    choices.push(Action::BetTo(rng.random_range(range.clone())));
                }
                if let Some(range) = &legal.raise_to {
                    choices.push(Action::RaiseTo(rng.random_range(range.clone())));
                }
                let action = choices[rng.random_range(..choices.len())];
                hand.apply(decision.seat, action).unwrap();
                actions += 1;
                assert!(actions < 1_000, "hand {hand_number} did not finish");
            }
            let result = hand.result().unwrap();
            assert_eq!(
                result.stacks.iter().sum::<u32>(),
                SEATS as u32 * STARTING_STACK
            );
            if result.went_to_showdown {
                assert!(result.board.iter().all(Option::is_some));
            }
        }
    }
}
