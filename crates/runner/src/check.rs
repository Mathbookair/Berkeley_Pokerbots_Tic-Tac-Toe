use crate::process::{Fault, LaunchError, Process};
use crate::simulate::FaultLocation;
use crate::Bundle;
use poker_core::{Action, Card, Deck, Hand, Street, CHIPS_PER_BB};

/// The validation stage and bounded stderr tail when a bot fails a local check.
#[derive(Debug, thiserror::Error)]
#[error("{stage}: {message}")]
pub struct CheckError {
    pub stage: &'static str,
    pub message: String,
    pub stderr_tail: String,
}

impl From<LaunchError> for CheckError {
    fn from(error: LaunchError) -> Self {
        Self {
            stage: "launch",
            message: error.to_string(),
            stderr_tail: String::new(),
        }
    }
}

pub async fn check_bot(bundle: &Bundle) -> Result<(), CheckError> {
    let mut process = Process::start(bundle)?;
    let result = check_protocol(&mut process).await;
    process.shutdown().await;
    result.map_err(|(location, error)| CheckError {
        stage: if matches!(location, FaultLocation::Handshake) {
            "handshake"
        } else {
            "decision"
        },
        message: if matches!(location, FaultLocation::Handshake) {
            error.to_string()
        } else {
            format!("{location}: {error}")
        }
        .chars()
        .take(512)
        .collect(),
        stderr_tail: process.stderr_tail(),
    })
}

pub(crate) async fn check_protocol(process: &mut Process) -> Result<(), (FaultLocation, Fault)> {
    process
        .ready(1, 1)
        .await
        .map_err(|error| (FaultLocation::Handshake, error))?;
    check_decisions(process).await
}

async fn check_decisions(process: &mut Process) -> Result<(), (FaultLocation, Fault)> {
    for (hand_number, facing_bet, button) in [(1, false, 0), (2, true, 5)] {
        let deck = Deck::from_cards(Card::all()).expect("standard deck is unique");
        let mut hand = Hand::start(deck, button).expect("valid scripted hand");
        for checked_street in [Street::Flop, Street::Turn, Street::River] {
            if facing_bet {
                hand.apply(0, Action::BetTo(CHIPS_PER_BB))
                    .expect("scripted opener can bet");
            }
            let decision = hand.decision().expect("scripted decision exists");
            debug_assert_eq!(decision.seat, 1);
            debug_assert_eq!(decision.street, checked_street);
            process
                .action(hand_number, &decision)
                .await
                .map_err(|error| {
                    (
                        FaultLocation::Decision {
                            hand: hand_number,
                            street: decision.street,
                            action: decision.history.len() + 1,
                        },
                        error,
                    )
                })?;
            // Follow the script even when a legal bot response would end its participation.
            while let Some(decision) = hand
                .decision()
                .filter(|decision| decision.street == checked_street)
            {
                let action = if facing_bet {
                    Action::Call
                } else {
                    Action::Check
                };
                hand.apply(decision.seat, action)
                    .expect("scripted action is legal");
            }
        }
        process
            .hand_result(
                hand_number,
                1,
                hand.result().expect("scripted hand completed"),
            )
            .await
            .map_err(|error| (FaultLocation::HandResult { hand: hand_number }, error))?;
    }
    Ok(())
}
