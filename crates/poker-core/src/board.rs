use crate::{Card, Deck};

pub const WINNING_LINES: [[usize; 3]; 8] = [
    [0, 1, 2],
    [3, 4, 5],
    [6, 7, 8],
    [0, 3, 6],
    [1, 4, 7],
    [2, 5, 8],
    [0, 4, 8],
    [2, 4, 6],
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Street {
    Flop,
    Turn,
    River,
}

impl Street {
    pub(crate) fn next(self) -> Option<Self> {
        match self {
            Self::Flop => Some(Self::Turn),
            Self::Turn => Some(Self::River),
            Self::River => None,
        }
    }
}

#[derive(Default)]
pub(crate) struct Board {
    cells: [Option<Card>; 9],
}

impl Board {
    pub(crate) fn reveal(&mut self, street: Street, deck: &mut Deck) {
        let indices: &[usize] = match street {
            Street::Flop => &[1, 3, 5, 7],
            Street::Turn => &[0, 2, 6, 8],
            Street::River => &[4],
        };
        for &index in indices {
            self.cells[index] = Some(deck.deal().expect("deck length was validated"));
        }
    }

    pub(crate) fn visible(&self) -> [Option<Card>; 9] {
        self.cells
    }

    pub(crate) fn complete(&self) -> [Card; 9] {
        self.cells
            .map(|card| card.expect("showdown follows the river"))
    }
}
