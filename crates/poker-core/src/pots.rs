use crate::betting::Seat;
use crate::{Chips, HandStrength, SeatStatus, SEATS};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UncalledReturn {
    pub seat: usize,
    pub amount: Chips,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PotAward {
    pub amount: Chips,
    pub eligible: Vec<usize>,
    pub winners: Vec<(usize, Chips)>,
}

pub(crate) fn return_uncalled(seats: &mut [Seat; SEATS]) -> Option<UncalledReturn> {
    let highest = (0..SEATS).max_by_key(|&seat| seats[seat].total)?;
    let matched = (0..SEATS)
        .filter(|&seat| seat != highest)
        .map(|seat| seats[seat].total)
        .max()?;
    let amount = seats[highest].total - matched;
    if amount == 0 {
        return None;
    }
    seats[highest].total -= amount;
    seats[highest].stack += amount;
    Some(UncalledReturn {
        seat: highest,
        amount,
    })
}

pub(crate) fn award(
    seats: &mut [Seat; SEATS],
    button: usize,
    strengths: [Option<HandStrength>; SEATS],
) -> Vec<PotAward> {
    let order = (1..=SEATS).map(|offset| (button + offset) % SEATS);
    let contenders: Vec<_> = order
        .filter(|&seat| seats[seat].status != SeatStatus::Folded)
        .collect();
    let mut limits: Vec<_> = contenders.iter().map(|&seat| seats[seat].total).collect();
    limits.sort_unstable();
    limits.dedup();

    let mut previous = 0;
    let mut awards = Vec::with_capacity(limits.len());
    let final_limit = limits.last().copied();
    for limit in limits {
        let last_layer = Some(limit) == final_limit;
        let mut amount = 0;
        for seat in seats.iter() {
            // Folded contributions beyond the last eligible layer belong to that layer.
            let upper = if last_layer {
                seat.total
            } else {
                seat.total.min(limit)
            };
            amount += upper.saturating_sub(previous);
        }
        previous = limit;

        let eligible: Vec<_> = contenders
            .iter()
            .copied()
            .filter(|&seat| seats[seat].total >= limit)
            .collect();
        let best = eligible.iter().filter_map(|&seat| strengths[seat]).max();
        let winners: Vec<_> = eligible
            .iter()
            .copied()
            .filter(|&seat| strengths[seat] == best)
            .collect();
        let count = winners.len() as Chips;
        let winners = winners
            .into_iter()
            .enumerate()
            .map(|(index, seat)| {
                let share = amount / count + Chips::from((index as Chips) < amount % count);
                seats[seat].stack += share;
                (seat, share)
            })
            .collect();
        awards.push(PotAward {
            amount,
            eligible,
            winners,
        });
    }
    awards
}
