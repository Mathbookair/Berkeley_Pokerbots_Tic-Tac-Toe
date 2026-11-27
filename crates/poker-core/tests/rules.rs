use poker_core::{
    best_tic_tac_toe_hand, Action, ActionError, Card, Deck, Hand, HandCategory, HandError, Street,
    UncalledReturn, ANTE, SEATS, STARTING_STACK,
};

fn cards<const N: usize>(notation: &str) -> [Card; N] {
    notation
        .split_whitespace()
        .map(|card| card.parse().unwrap())
        .collect::<Vec<_>>()
        .try_into()
        .unwrap()
}

fn apply(hand: &mut Hand, action: Action) {
    let seat = hand.decision().unwrap().seat;
    hand.apply(seat, action).unwrap();
}

#[test]
fn every_board_line_can_make_the_winning_hand() {
    let hole = cards("As Ks 2d 3d");
    let royal_board: [Card; 3] = cards("Ts Js Qs");
    let lines = [
        [0, 1, 2],
        [3, 4, 5],
        [6, 7, 8],
        [0, 3, 6],
        [1, 4, 7],
        [2, 5, 8],
        [0, 4, 8],
        [2, 4, 6],
    ];
    for line in lines {
        let mut board = cards("2c 3c 4c 5c 6d 7d 8d 9d Td");
        for (index, card) in line.into_iter().zip(royal_board) {
            board[index] = card;
        }
        assert_eq!(
            best_tic_tac_toe_hand(hole, board).category(),
            HandCategory::StraightFlush,
            "{line:?}"
        );
    }
}

#[test]
fn rejects_off_line_and_four_hole_card_straight_flushes() {
    let off_line = best_tic_tac_toe_hand(cards("As Ks 2d 3d"), cards("Ts Js 4c Qs 6d 7d 8d 9d Td"));
    let too_many_hole_cards =
        best_tic_tac_toe_hand(cards("As Ks Qs Js"), cards("2c 3c 4c 5c Ts 7d 8d 9d Td"));
    assert_ne!(off_line.category(), HandCategory::StraightFlush);
    assert_ne!(too_many_hole_cards.category(), HandCategory::StraightFlush);
}

#[test]
fn exact_board_reveal_order_and_one_private_hand_per_decision() {
    let deck = Card::all();
    let mut hand = Hand::start(Deck::from_cards(deck.clone()).unwrap(), 0).unwrap();
    let mut expected = [None; 9];
    let mut next_card = 24;

    for (street, indices) in [
        (Street::Flop, &[1, 3, 5, 7][..]),
        (Street::Turn, &[0, 2, 6, 8][..]),
        (Street::River, &[4][..]),
    ] {
        for &index in indices {
            expected[index] = Some(deck[next_card]);
            next_card += 1;
        }
        for offset in 0..SEATS {
            let decision = hand.decision().unwrap();
            assert_eq!(decision.seat, (offset + 1) % SEATS);
            assert_eq!(decision.street, street);
            assert_eq!(decision.board, expected);
            assert_eq!(
                decision.hole_cards,
                std::array::from_fn(|round| deck[round * SEATS + offset])
            );
            for seat in decision.seats {
                assert_eq!(seat.stack, STARTING_STACK - ANTE);
                assert_eq!(seat.committed_total, ANTE);
                assert_eq!(seat.committed_street, 0);
            }
            apply(&mut hand, Action::Check);
        }
    }
    let result = hand.result().unwrap();
    assert!(result.went_to_showdown);
    assert_eq!(result.board, expected);
    assert_eq!(
        result.stacks.iter().sum::<u32>(),
        STARTING_STACK * SEATS as u32
    );
}

#[test]
fn rejects_bad_deck_or_button_before_play() {
    let short = Deck::from_cards(Card::all()[..32].to_vec()).unwrap();
    assert!(matches!(Hand::start(short, 0), Err(HandError::ShortDeck)));
    let deck = Deck::from_cards(Card::all()).unwrap();
    assert!(matches!(
        Hand::start(deck, 6),
        Err(HandError::InvalidButton(6))
    ));
}

#[test]
fn illegal_actions_leave_the_hand_untouched_and_uncalled_chips_are_returned() {
    let mut hand = Hand::start(Deck::from_cards(Card::all()).unwrap(), 0).unwrap();
    assert_eq!(
        hand.apply(4, Action::Check),
        Err(ActionError::WrongSeat {
            expected: 1,
            received: 4
        })
    );
    assert_eq!(
        hand.apply(1, Action::BetTo(99)),
        Err(ActionError::Illegal(Action::BetTo(99)))
    );
    let decision = hand.decision().unwrap();
    assert_eq!(decision.seat, 1);
    assert!(decision.history.is_empty());
    assert!(decision
        .seats
        .iter()
        .all(|seat| seat.committed_total == ANTE));
    assert_eq!(decision.legal.bet_to, Some(100..=9800));

    apply(&mut hand, Action::BetTo(700));
    for _ in 0..5 {
        apply(&mut hand, Action::Fold);
    }
    let result = hand.result().unwrap();
    assert!(!result.went_to_showdown);
    assert_eq!(result.board[4], None);
    assert_eq!(
        result.uncalled,
        Some(UncalledReturn {
            seat: 1,
            amount: 700
        })
    );
    assert_eq!(result.pots[0].winners, vec![(1, 1200)]);
    assert_eq!(result.stacks, [9800, 11000, 9800, 9800, 9800, 9800]);
    assert_eq!(hand.apply(1, Action::Check), Err(ActionError::Complete));
}

#[test]
fn last_player_with_chips_must_answer_an_all_in() {
    let mut hand = Hand::start(Deck::from_cards(Card::all()).unwrap(), 0).unwrap();
    apply(&mut hand, Action::AllIn);
    for _ in 0..4 {
        apply(&mut hand, Action::Fold);
    }
    let decision = hand.decision().unwrap();
    assert_eq!(decision.seat, 0);
    assert_eq!(decision.legal.to_call, 9800);
    assert_eq!(decision.legal.raise_to, None);
    apply(&mut hand, Action::Call);
    let result = hand.result().unwrap();
    assert!(result.went_to_showdown);
    assert!(result.board.iter().all(Option::is_some));
    assert_eq!(result.stacks.iter().sum::<u32>(), 60000);
}

#[test]
fn dealer_button_moves_the_first_actor() {
    for button in 0..SEATS {
        let hand = Hand::start(Deck::from_cards(Card::all()).unwrap(), button).unwrap();
        assert_eq!(hand.decision().unwrap().seat, (button + 1) % SEATS);
    }
}
