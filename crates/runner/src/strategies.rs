use clap::ValueEnum;
use poker_core::{Action, Decision};

#[derive(Clone, Copy, Debug, ValueEnum, PartialEq, Eq)]
pub enum Strategy {
    Fold,
    Call,
    Raise,
}

impl Strategy {
    pub fn name(self) -> &'static str {
        match self {
            Self::Fold => "fold",
            Self::Call => "call",
            Self::Raise => "raise",
        }
    }

    pub(crate) fn act(self, decision: &Decision<'_>) -> Action {
        let legal = &decision.legal;
        if self == Self::Raise {
            if let Some(range) = &legal.bet_to {
                return Action::BetTo(*range.start());
            }
            if let Some(range) = &legal.raise_to {
                return Action::RaiseTo(*range.start());
            }
        }
        if legal.can_check {
            Action::Check
        } else if self == Self::Fold {
            Action::Fold
        } else {
            Action::Call
        }
    }
}
