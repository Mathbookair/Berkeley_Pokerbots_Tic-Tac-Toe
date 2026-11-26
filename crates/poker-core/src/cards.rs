//! Cards, ranks, suits, and ordered decks.

use std::fmt;
use std::str::FromStr;

#[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Card(u8);

impl fmt::Debug for Card {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

impl Card {
    pub fn new(rank: Rank, suit: Suit) -> Self {
        Card((rank as u8) * 4 + (suit as u8))
    }

    /// Construct from a raw index in `0..52` (rank-major).
    pub fn from_index(idx: u8) -> Option<Self> {
        if idx < 52 {
            Some(Card(idx))
        } else {
            None
        }
    }

    pub fn index(self) -> u8 {
        self.0
    }

    pub fn rank(self) -> Rank {
        Rank::from_u8(self.0 / 4).expect("card index in range")
    }

    pub fn suit(self) -> Suit {
        match self.0 % 4 {
            0 => Suit::Clubs,
            1 => Suit::Diamonds,
            2 => Suit::Hearts,
            _ => Suit::Spades,
        }
    }

    /// All 52 cards in rank-major order.
    pub fn all() -> Vec<Card> {
        (0..52).map(Card).collect()
    }
}

impl FromStr for Card {
    type Err = CardParseError;

    fn from_str(s: &str) -> Result<Self, CardParseError> {
        let chars: Vec<char> = s.trim().chars().collect();
        if chars.len() != 2 {
            return Err(CardParseError::InvalidLength);
        }
        let rank = Rank::from_char(chars[0]).ok_or(CardParseError::InvalidRank)?;
        let suit = Suit::from_char(chars[1]).ok_or(CardParseError::InvalidSuit)?;
        Ok(Card::new(rank, suit))
    }
}

impl fmt::Display for Card {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}{}", self.rank().to_char(), self.suit().to_char())
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Rank {
    Two = 0,
    Three = 1,
    Four = 2,
    Five = 3,
    Six = 4,
    Seven = 5,
    Eight = 6,
    Nine = 7,
    Ten = 8,
    Jack = 9,
    Queen = 10,
    King = 11,
    Ace = 12,
}

impl Rank {
    pub const ALL: [Rank; 13] = [
        Rank::Two,
        Rank::Three,
        Rank::Four,
        Rank::Five,
        Rank::Six,
        Rank::Seven,
        Rank::Eight,
        Rank::Nine,
        Rank::Ten,
        Rank::Jack,
        Rank::Queen,
        Rank::King,
        Rank::Ace,
    ];

    pub fn from_u8(v: u8) -> Option<Rank> {
        Rank::ALL.get(v as usize).copied()
    }

    pub fn from_char(c: char) -> Option<Rank> {
        Some(match c.to_ascii_uppercase() {
            '2' => Rank::Two,
            '3' => Rank::Three,
            '4' => Rank::Four,
            '5' => Rank::Five,
            '6' => Rank::Six,
            '7' => Rank::Seven,
            '8' => Rank::Eight,
            '9' => Rank::Nine,
            'T' => Rank::Ten,
            'J' => Rank::Jack,
            'Q' => Rank::Queen,
            'K' => Rank::King,
            'A' => Rank::Ace,
            _ => return None,
        })
    }

    pub fn to_char(self) -> char {
        match self {
            Rank::Two => '2',
            Rank::Three => '3',
            Rank::Four => '4',
            Rank::Five => '5',
            Rank::Six => '6',
            Rank::Seven => '7',
            Rank::Eight => '8',
            Rank::Nine => '9',
            Rank::Ten => 'T',
            Rank::Jack => 'J',
            Rank::Queen => 'Q',
            Rank::King => 'K',
            Rank::Ace => 'A',
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Suit {
    Clubs = 0,
    Diamonds = 1,
    Hearts = 2,
    Spades = 3,
}

impl Suit {
    pub fn from_char(c: char) -> Option<Suit> {
        Some(match c.to_ascii_lowercase() {
            'c' => Suit::Clubs,
            'd' => Suit::Diamonds,
            'h' => Suit::Hearts,
            's' => Suit::Spades,
            _ => return None,
        })
    }

    pub fn to_char(self) -> char {
        match self {
            Suit::Clubs => 'c',
            Suit::Diamonds => 'd',
            Suit::Hearts => 'h',
            Suit::Spades => 's',
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum CardParseError {
    #[error("card string must be exactly two characters, e.g. \"As\"")]
    InvalidLength,
    #[error("invalid rank character (expected 2-9, T, J, Q, K or A)")]
    InvalidRank,
    #[error("invalid suit character (expected c, d, h or s)")]
    InvalidSuit,
    #[error("duplicate card {0}")]
    Duplicate(Card),
}

/// An ordered deck, consumed from the first supplied card to the last.
pub struct Deck {
    cards: std::vec::IntoIter<Card>,
}

impl Deck {
    pub fn from_cards(cards: Vec<Card>) -> Result<Self, CardParseError> {
        let mut seen = [false; 52];
        for &card in &cards {
            if std::mem::replace(&mut seen[usize::from(card.index())], true) {
                return Err(CardParseError::Duplicate(card));
            }
        }
        Ok(Self {
            cards: cards.into_iter(),
        })
    }

    pub(crate) fn deal(&mut self) -> Option<Card> {
        self.cards.next()
    }

    pub(crate) fn remaining(&self) -> usize {
        self.cards.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_all_cards() {
        for card in Card::all() {
            assert_eq!(card.to_string().parse::<Card>().unwrap(), card);
        }
    }

    #[test]
    fn ordered_decks_preserve_input_order_and_reject_duplicates() {
        let ace = "As".parse().unwrap();
        let king = "Kd".parse().unwrap();
        let mut deck = Deck::from_cards(vec![ace, king]).unwrap();
        assert_eq!(deck.deal(), Some(ace));
        assert_eq!(deck.deal(), Some(king));
        assert_eq!(deck.deal(), None);
        assert!(
            matches!(Deck::from_cards(vec![ace, ace]), Err(CardParseError::Duplicate(card)) if card == ace)
        );
    }
}
