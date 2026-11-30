//! Standard five-card ranking and Tic Tac Toe showdown selection.

use crate::board::WINNING_LINES;
use crate::cards::{Card, Rank};
use std::fmt;

/// Totally ordered hand strength. Higher is better. Encodes the category in the top bits and up
/// to five tie-break ranks (4 bits each) below it, so a plain integer comparison is a correct
/// poker comparison.
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct HandStrength(u32);

impl HandStrength {
    fn new(category: HandCategory, tiebreak: &[Rank]) -> Self {
        let mut value = (category as u32) << 20;
        for (i, &r) in tiebreak.iter().take(5).enumerate() {
            value |= (r as u32) << (16 - i * 4);
        }
        HandStrength(value)
    }

    pub fn category(&self) -> HandCategory {
        HandCategory::from_u32((self.0 >> 20) & 0xF)
    }

    /// The tie-break ranks in significance order (e.g. `[Ace, King]` for a full house aces over kings).
    pub fn tiebreak(&self) -> Vec<Rank> {
        let mut out = Vec::new();
        let n = match self.category() {
            HandCategory::HighCard | HandCategory::Flush => 5,
            HandCategory::Pair => 4,
            HandCategory::TwoPair | HandCategory::ThreeOfAKind => 3,
            HandCategory::FullHouse | HandCategory::FourOfAKind => 2,
            HandCategory::Straight | HandCategory::StraightFlush => 1,
        };
        for i in 0..n {
            let v = (self.0 >> (16 - i * 4)) & 0xF;
            if let Some(r) = Rank::from_u8(v as u8) {
                out.push(r);
            }
        }
        out
    }
}

impl fmt::Display for HandStrength {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let tb: String = self.tiebreak().iter().map(|r| r.to_char()).collect();
        write!(f, "{}({})", self.category(), tb)
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HandCategory {
    HighCard = 0,
    Pair = 1,
    TwoPair = 2,
    ThreeOfAKind = 3,
    Straight = 4,
    Flush = 5,
    FullHouse = 6,
    FourOfAKind = 7,
    StraightFlush = 8,
}

impl HandCategory {
    fn from_u32(v: u32) -> Self {
        match v {
            0 => HandCategory::HighCard,
            1 => HandCategory::Pair,
            2 => HandCategory::TwoPair,
            3 => HandCategory::ThreeOfAKind,
            4 => HandCategory::Straight,
            5 => HandCategory::Flush,
            6 => HandCategory::FullHouse,
            7 => HandCategory::FourOfAKind,
            _ => HandCategory::StraightFlush,
        }
    }
}

impl fmt::Display for HandCategory {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let s = match self {
            HandCategory::HighCard => "HighCard",
            HandCategory::Pair => "Pair",
            HandCategory::TwoPair => "TwoPair",
            HandCategory::ThreeOfAKind => "ThreeOfAKind",
            HandCategory::Straight => "Straight",
            HandCategory::Flush => "Flush",
            HandCategory::FullHouse => "FullHouse",
            HandCategory::FourOfAKind => "FourOfAKind",
            HandCategory::StraightFlush => "StraightFlush",
        };
        f.write_str(s)
    }
}

/// Groups sorted by count and then rank, both descending.
fn group_ranks(sorted_desc: &[Rank; 5]) -> [(Rank, u8); 5] {
    let mut groups = [(Rank::Two, 0); 5];
    groups[0] = (sorted_desc[0], 1);
    let mut used = 1;
    for &rank in &sorted_desc[1..] {
        let last = &mut groups[used - 1];
        if last.0 == rank {
            last.1 += 1;
        } else {
            groups[used] = (rank, 1);
            used += 1;
        }
    }
    if used < sorted_desc.len() {
        groups[..used].sort_unstable_by(|a, b| b.1.cmp(&a.1).then(b.0.cmp(&a.0)));
    }
    groups
}

fn evaluate_five(cards: [Card; 5]) -> HandStrength {
    let mut ranks = cards.map(Card::rank);
    ranks.sort_by(|a, b| b.cmp(a));
    let is_flush = cards.iter().all(|c| c.suit() == cards[0].suit());
    let straight_high = straight_high_card(&ranks);

    if let Some(high) = straight_high {
        if is_flush {
            return HandStrength::new(HandCategory::StraightFlush, &[high]);
        }
    }

    let groups = group_ranks(&ranks);

    if groups[0].1 == 4 {
        return HandStrength::new(HandCategory::FourOfAKind, &[groups[0].0, groups[1].0]);
    }
    if groups[0].1 == 3 && groups[1].1 == 2 {
        return HandStrength::new(HandCategory::FullHouse, &[groups[0].0, groups[1].0]);
    }
    if is_flush {
        return HandStrength::new(HandCategory::Flush, &ranks);
    }
    if let Some(high) = straight_high {
        return HandStrength::new(HandCategory::Straight, &[high]);
    }
    if groups[0].1 == 3 {
        return HandStrength::new(
            HandCategory::ThreeOfAKind,
            &[groups[0].0, groups[1].0, groups[2].0],
        );
    }
    if groups[0].1 == 2 && groups[1].1 == 2 {
        return HandStrength::new(
            HandCategory::TwoPair,
            &[groups[0].0, groups[1].0, groups[2].0],
        );
    }
    if groups[0].1 == 2 {
        return HandStrength::new(
            HandCategory::Pair,
            &[groups[0].0, groups[1].0, groups[2].0, groups[3].0],
        );
    }
    HandStrength::new(HandCategory::HighCard, &ranks)
}

/// Returns the high card of the straight if the five distinct ranks form one. The wheel
/// (A-2-3-4-5) is a five-high straight.
fn straight_high_card(sorted_desc: &[Rank]) -> Option<Rank> {
    if sorted_desc == [Rank::Ace, Rank::Five, Rank::Four, Rank::Three, Rank::Two] {
        return Some(Rank::Five);
    }
    for i in 1..5 {
        if sorted_desc[i - 1] as u8 != sorted_desc[i] as u8 + 1 {
            return None;
        }
    }
    Some(sorted_desc[0])
}

/// Rank a complete Tic Tac Toe hand using one board line and exactly two hole cards.
pub fn best_tic_tac_toe_hand(hole: [Card; 4], board: [Card; 9]) -> HandStrength {
    let mut best = HandStrength(0);
    for [a, b, c] in WINNING_LINES {
        for first in 0..hole.len() {
            for second in first + 1..hole.len() {
                let strength =
                    evaluate_five([hole[first], hole[second], board[a], board[b], board[c]]);
                best = best.max(strength);
            }
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(s: &str) -> HandStrength {
        evaluate_five(
            s.split_whitespace()
                .map(|card| card.parse().unwrap())
                .collect::<Vec<_>>()
                .try_into()
                .unwrap(),
        )
    }

    #[test]
    fn categories() {
        assert_eq!(ev("As Ks Qs Js Ts").category(), HandCategory::StraightFlush);
        assert_eq!(ev("As Ad Ah Ac Ts").category(), HandCategory::FourOfAKind);
        assert_eq!(ev("As Ad Ah Kc Ks").category(), HandCategory::FullHouse);
        assert_eq!(ev("As 2s 5s Js Ts").category(), HandCategory::Flush);
        assert_eq!(ev("9d 8s 7s 6s 5s").category(), HandCategory::Straight);
        assert_eq!(ev("As Ad Ah 3c Ts").category(), HandCategory::ThreeOfAKind);
        assert_eq!(ev("As Ad Kh Kc Ts").category(), HandCategory::TwoPair);
        assert_eq!(ev("As Ad 2h Kc Ts").category(), HandCategory::Pair);
        assert_eq!(ev("As 3d 2h Kc Ts").category(), HandCategory::HighCard);
    }

    #[test]
    fn wheel_is_five_high_and_loses_to_six_high() {
        let wheel = ev("As 2d 3h 4c 5s");
        let six = ev("2s 3d 4h 5c 6s");
        let broadway = ev("As Kd Qh Jc Ts");
        assert_eq!(wheel.category(), HandCategory::Straight);
        assert!(wheel < six);
        assert!(six < broadway);
        assert_eq!(wheel.tiebreak(), vec![Rank::Five]);
    }

    #[test]
    fn steel_wheel_loses_to_higher_straight_flush() {
        let sw = ev("As 2s 3s 4s 5s");
        let sf6 = ev("2h 3h 4h 5h 6h");
        assert_eq!(sw.category(), HandCategory::StraightFlush);
        assert!(sw < sf6);
    }

    #[test]
    fn kicker_ordering() {
        assert!(ev("As Ad Kh 5c 2s") > ev("As Ad Qh Jc Ts"));
        assert!(ev("Ks Kd Qh Qc 2s") > ev("Ks Kd Jh Jc As"));
        assert!(ev("As Ks Qs 9s 2s") > ev("As Ks Qs 8s 7s"));
        assert_eq!(ev("As Kd Qh Jc 9s"), ev("Ah Kc Qd Js 9d"));
    }

    #[test]
    fn exhaustive_five_card_categories_match_known_distribution() {
        let cards = Card::all();
        let mut counts = [0_u32; 9];
        let mut ranks = std::collections::HashSet::new();
        for a in 0..cards.len() {
            for b in a + 1..cards.len() {
                for c in b + 1..cards.len() {
                    for d in c + 1..cards.len() {
                        for e in d + 1..cards.len() {
                            let strength =
                                evaluate_five([cards[a], cards[b], cards[c], cards[d], cards[e]]);
                            counts[strength.category() as usize] += 1;
                            ranks.insert(strength);
                        }
                    }
                }
            }
        }
        assert_eq!(
            counts,
            [1_302_540, 1_098_240, 123_552, 54_912, 10_200, 5_108, 3_744, 624, 40]
        );
        assert_eq!(ranks.len(), 7_462);
    }
}
