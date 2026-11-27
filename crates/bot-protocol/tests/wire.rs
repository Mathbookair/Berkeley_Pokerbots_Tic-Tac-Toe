use bot_protocol::{Action as WireAction, BotMessage, EngineMessage, VERSION};
use poker_core::{Action, Card, Deck, Hand, Street, SEATS};
use serde_json::Value;

#[test]
fn golden_exchange_matches_the_engine_and_round_trips() {
    let fixture = include_str!("../../../fixtures/protocol/v1.jsonl");
    let messages: Vec<Value> = fixture
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    let mut hand = Hand::start(Deck::from_cards(Card::all()).unwrap(), 0).unwrap();
    let hello = EngineMessage::Hello {
        protocol_version: VERSION,
        entrant: 2,
        seat: 1,
    };
    let request = EngineMessage::request(1, 1, 100, &hand.decision().unwrap());
    let action = BotMessage::Action {
        request_id: 1,
        action: WireAction::BetTo(100),
    };
    hand.apply(1, Action::BetTo(100)).unwrap();
    while let Some(decision) = hand.decision() {
        hand.apply(decision.seat, Action::Fold).unwrap();
    }
    let result = EngineMessage::result(1, 1, hand.result().unwrap());

    for (index, message) in [
        (0, hello),
        (2, request),
        (4, result),
        (5, EngineMessage::Goodbye),
    ] {
        assert_eq!(serde_json::to_value(&message).unwrap(), messages[index]);
        assert_eq!(
            serde_json::from_value::<EngineMessage>(messages[index].clone()).unwrap(),
            message
        );
    }
    for (index, message) in [
        (
            1,
            BotMessage::Ready {
                protocol_version: VERSION,
            },
        ),
        (3, action),
    ] {
        assert_eq!(serde_json::to_value(&message).unwrap(), messages[index]);
        assert_eq!(
            serde_json::from_value::<BotMessage>(messages[index].clone()).unwrap(),
            message
        );
    }
}

#[test]
fn projected_requests_only_contain_the_acting_seats_cards() {
    let mut hand = Hand::start(Deck::from_cards(Card::all()).unwrap(), 0).unwrap();
    for (street, visible) in [
        (Street::Flop, vec![1, 3, 5, 7]),
        (Street::Turn, vec![0, 1, 2, 3, 5, 6, 7, 8]),
        (Street::River, (0..9).collect()),
    ] {
        for offset in 0..SEATS {
            let decision = hand.decision().unwrap();
            assert_eq!(decision.street, street);
            let request =
                serde_json::to_value(EngineMessage::request(1, 1, 100, &decision)).unwrap();
            let context = &request["context"];
            let own = (0..4)
                .map(|round| Card::all()[round * SEATS + offset].to_string())
                .collect::<Vec<_>>();
            assert_eq!(context["hole_cards"], serde_json::json!(own));
            let cells = context["board"].as_array().unwrap();
            assert_eq!(
                cells
                    .iter()
                    .enumerate()
                    .filter_map(|(i, v)| (!v.is_null()).then_some(i))
                    .collect::<Vec<_>>(),
                visible
            );
            assert!(context["seats"].as_array().unwrap().iter().all(|seat| seat
                .as_object()
                .unwrap()
                .len()
                == 4));
            assert!(!request.to_string().contains("seed"));
            hand.apply(decision.seat, Action::Check).unwrap();
        }
    }
}
