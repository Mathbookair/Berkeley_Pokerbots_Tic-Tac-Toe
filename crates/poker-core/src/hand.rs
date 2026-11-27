use crate::betting::Betting;
use crate::board::Board;
use crate::{
    best_tic_tac_toe_hand, pots, Action, Card, Chips, Deck, LegalActions, PotAward, SeatStatus,
    Street, UncalledReturn, SEATS, STARTING_STACK,
};

const HOLE_CARDS: usize = 4;
const DEAL_SIZE: usize = SEATS * HOLE_CARDS + 9;

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum HandError {
    #[error("dealer button seat {0} is outside the table")]
    InvalidButton(usize),
    #[error("six-handed play requires at least {DEAL_SIZE} cards in the deck")]
    ShortDeck,
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum ActionError {
    #[error("the hand is complete")]
    Complete,
    #[error("seat {expected} must act, but seat {received} tried to act")]
    WrongSeat { expected: usize, received: usize },
    #[error("{0:?} is not legal for the acting seat")]
    Illegal(Action),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SeatView {
    pub stack: Chips,
    pub committed_street: Chips,
    pub committed_total: Chips,
    pub status: SeatStatus,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HistoryEntry {
    pub street: Street,
    pub seat: usize,
    pub action: Action,
    pub chips_added: Chips,
}

/// The acting player's view. Other private cards and the undealt deck stay inside the hand.
#[derive(Debug, PartialEq, Eq)]
pub struct Decision<'a> {
    pub seat: usize,
    pub button: usize,
    pub street: Street,
    pub hole_cards: [Card; HOLE_CARDS],
    pub board: [Option<Card>; 9],
    pub seats: [SeatView; SEATS],
    pub history: &'a [HistoryEntry],
    pub legal: LegalActions,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HandResult {
    pub stacks: [Chips; SEATS],
    pub board: [Option<Card>; 9],
    pub went_to_showdown: bool,
    pub uncalled: Option<UncalledReturn>,
    pub pots: Vec<PotAward>,
}

pub struct Hand {
    deck: Deck,
    board: Board,
    hole_cards: [[Card; HOLE_CARDS]; SEATS],
    betting: Betting,
    button: usize,
    street: Street,
    actor: Option<usize>,
    history: Vec<HistoryEntry>,
    result: Option<HandResult>,
}

impl Hand {
    /// Start a fresh six-handed game at 100 BB per seat.
    pub fn start(deck: Deck, button: usize) -> Result<Self, HandError> {
        Self::start_with_stacks(deck, button, [STARTING_STACK; SEATS])
    }

    fn start_with_stacks(
        mut deck: Deck,
        button: usize,
        stacks: [Chips; SEATS],
    ) -> Result<Self, HandError> {
        if button >= SEATS {
            return Err(HandError::InvalidButton(button));
        }
        if deck.remaining() < DEAL_SIZE {
            return Err(HandError::ShortDeck);
        }
        let dealt: [Card; SEATS * HOLE_CARDS] =
            std::array::from_fn(|_| deck.deal().expect("deck length was validated"));
        let hole_cards = std::array::from_fn(|seat| {
            let offset = (seat + SEATS - button - 1) % SEATS;
            std::array::from_fn(|round| dealt[round * SEATS + offset])
        });
        let mut board = Board::default();
        board.reveal(Street::Flop, &mut deck);
        let mut hand = Self {
            deck,
            board,
            hole_cards,
            betting: Betting::new(stacks),
            button,
            street: Street::Flop,
            actor: None,
            history: Vec::new(),
            result: None,
        };
        hand.advance(button);
        Ok(hand)
    }

    pub fn decision(&self) -> Option<Decision<'_>> {
        let seat = self.actor?;
        Some(Decision {
            seat,
            button: self.button,
            street: self.street,
            hole_cards: self.hole_cards[seat],
            board: self.board.visible(),
            seats: self.betting.seats.map(|state| SeatView {
                stack: state.stack,
                committed_street: state.street,
                committed_total: state.total,
                status: state.status,
            }),
            history: &self.history,
            legal: self.betting.legal(seat),
        })
    }

    pub fn apply(&mut self, seat: usize, action: Action) -> Result<(), ActionError> {
        let expected = self.actor.ok_or(ActionError::Complete)?;
        if seat != expected {
            return Err(ActionError::WrongSeat {
                expected,
                received: seat,
            });
        }
        if !self.betting.legal(seat).allows(action) {
            return Err(ActionError::Illegal(action));
        }
        let chips_added = self.betting.apply(seat, action);
        self.history.push(HistoryEntry {
            street: self.street,
            seat,
            action,
            chips_added,
        });
        self.advance(seat);
        Ok(())
    }

    pub fn history(&self) -> &[HistoryEntry] {
        &self.history
    }

    pub fn result(&self) -> Option<&HandResult> {
        self.result.as_ref()
    }

    fn advance(&mut self, mut after_seat: usize) {
        loop {
            if self.betting.contenders() == 1 {
                self.finish(false);
                return;
            }
            self.actor = (1..=SEATS)
                .map(|offset| (after_seat + offset) % SEATS)
                .find(|&seat| self.betting.needs_action(seat));
            if self.actor.is_some() {
                return;
            }
            let Some(next) = self.street.next() else {
                self.finish(true);
                return;
            };
            self.street = next;
            self.betting.next_street();
            self.board.reveal(next, &mut self.deck);
            after_seat = self.button;
        }
    }

    fn finish(&mut self, showdown: bool) {
        self.actor = None;
        let strengths = if showdown {
            let board = self.board.complete();
            std::array::from_fn(|seat| {
                (self.betting.seats[seat].status != SeatStatus::Folded)
                    .then(|| best_tic_tac_toe_hand(self.hole_cards[seat], board))
            })
        } else {
            [None; SEATS]
        };
        let uncalled = pots::return_uncalled(&mut self.betting.seats);
        let pots = pots::award(&mut self.betting.seats, self.button, strengths);
        self.result = Some(HandResult {
            stacks: self.betting.seats.map(|seat| seat.stack),
            board: self.board.visible(),
            went_to_showdown: showdown,
            uncalled,
            pots,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ANTE;

    fn apply(hand: &mut Hand, action: Action) {
        let seat = hand.decision().unwrap().seat;
        hand.apply(seat, action).unwrap();
    }

    fn scripted_deck(hands: [&str; SEATS], grid: [&str; 9]) -> Deck {
        let cards = hands.map(|hand| {
            hand.split_whitespace()
                .map(|card| card.parse().unwrap())
                .collect::<Vec<Card>>()
        });
        let rounds: [[Card; SEATS]; HOLE_CARDS] = std::array::from_fn(|round| {
            std::array::from_fn(|offset| cards[(offset + 1) % SEATS][round])
        });
        let mut ordered: Vec<_> = rounds.into_iter().flatten().collect();
        for index in [1, 3, 5, 7, 0, 2, 6, 8, 4] {
            ordered.push(grid[index].parse().unwrap());
        }
        Deck::from_cards(ordered).unwrap()
    }

    #[test]
    fn cumulative_short_all_ins_reopen_only_at_a_full_raise() {
        for final_price in [399, 400] {
            let mut hand = Hand::start_with_stacks(
                Deck::from_cards(Card::all()).unwrap(),
                0,
                [
                    STARTING_STACK,
                    STARTING_STACK,
                    STARTING_STACK,
                    475,
                    final_price + ANTE,
                    STARTING_STACK,
                ],
            )
            .unwrap();
            apply(&mut hand, Action::BetTo(200));
            apply(&mut hand, Action::Call);
            apply(&mut hand, Action::AllIn);
            apply(&mut hand, Action::AllIn);
            apply(&mut hand, Action::Call);
            apply(&mut hand, Action::Call);

            let decision = hand.decision().unwrap();
            assert_eq!(decision.seat, 1);
            assert_eq!(decision.legal.to_call, final_price - 200);
            if final_price == 400 {
                assert_eq!(decision.legal.raise_to, Some(600..=9800));
                apply(&mut hand, Action::RaiseTo(600));
            } else {
                assert_eq!(decision.legal.raise_to, None);
                assert_eq!(decision.legal.all_in_to, None);
                apply(&mut hand, Action::Call);
            }
        }
    }

    #[test]
    fn side_pots_use_separate_eligible_hands_and_include_folded_antes() {
        let deck = scripted_deck(
            [
                "As Ks 2d 3d",
                "8s 9s 4d 5d",
                "Ah Kh 5c 8d",
                "Jc Jd 6c 8h",
                "Tc Td 5h 7d",
                "Ac Ad Kc Kd",
            ],
            ["Ts", "Js", "Qs", "2h", "4c", "6d", "7h", "9c", "3c"],
        );
        let mut hand = Hand::start_with_stacks(deck, 0, [200, 500, 900, 2000, 2000, 2000]).unwrap();
        for action in [
            Action::AllIn,
            Action::AllIn,
            Action::AllIn,
            Action::Call,
            Action::Fold,
        ] {
            apply(&mut hand, action);
        }
        let result = hand.result().unwrap();
        assert_eq!(result.uncalled, None);
        assert_eq!(
            result
                .pots
                .iter()
                .map(|p| p.winners.clone())
                .collect::<Vec<_>>(),
            vec![
                vec![(0, 1200)],
                vec![(1, 1200)],
                vec![(2, 1200)],
                vec![(3, 2200)]
            ]
        );
        assert!(result.pots.iter().all(|p| !p.eligible.contains(&5)));
        assert_eq!(result.stacks, [1200, 1200, 1200, 2200, 0, 1800]);
    }

    #[test]
    fn split_pot_awards_the_odd_chip_to_the_first_winner_after_the_button() {
        let deck = scripted_deck(
            [
                "Ac Ad Kc Kd",
                "As Ks 2d 3d",
                "Ah Kh 4d 5d",
                "2c 3c 5c 6c",
                "2s 3s 4s 5s",
                "6s 7s 8s 9s",
            ],
            ["Tc", "Jd", "Qh", "2h", "4c", "6d", "7h", "9c", "3h"],
        );
        let mut hand = Hand::start(deck, 0).unwrap();
        for action in [
            Action::BetTo(101),
            Action::Call,
            Action::Call,
            Action::Fold,
            Action::Fold,
            Action::Fold,
            Action::BetTo(100),
            Action::Call,
            Action::Fold,
            Action::Check,
            Action::Check,
        ] {
            apply(&mut hand, action);
        }
        let result = hand.result().unwrap();
        assert_eq!(result.pots[0].amount, 1703);
        assert_eq!(result.pots[0].winners, vec![(1, 852), (2, 851)]);
        assert_eq!(result.stacks.iter().sum::<u32>(), 60000);
    }
}
