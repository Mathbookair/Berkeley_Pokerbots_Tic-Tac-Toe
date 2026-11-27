//! Produce full six-seat tables with equal playing time over each bye cycle.

use poker_core::SEATS;
use rand::{rngs::StdRng, seq::SliceRandom, SeedableRng};

#[derive(Debug, PartialEq, Eq)]
pub struct Block {
    pub tables: Vec<[usize; SEATS]>,
    pub byes: Vec<usize>,
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum ScheduleError {
    #[error("at least six bots are required, got {0}")]
    TooFewBots(usize),
    #[error("the block count must be positive")]
    NoBlocks,
    #[error("hands per block and target table hands must be positive")]
    NoHands,
    #[error("target requires more than {0} blocks", u32::MAX)]
    TooManyBlocks,
    #[error(
        "{entrants} bots require a multiple of {cycle} blocks for equal hand counts, got {blocks}"
    )]
    IncompleteCycle {
        entrants: usize,
        cycle: usize,
        blocks: u32,
    },
}

pub struct Schedule {
    roster: Vec<usize>,
    byes: usize,
    remaining_blocks: u32,
    rng: StdRng,
}

impl Schedule {
    /// Round a minimum table-hand count up to the first complete bye cycle.
    pub fn blocks_for_target(
        entrants: usize,
        hands_per_block: u32,
        min_table_hands: u64,
    ) -> Result<u32, ScheduleError> {
        if entrants < SEATS {
            return Err(ScheduleError::TooFewBots(entrants));
        }
        if hands_per_block == 0 || min_table_hands == 0 {
            return Err(ScheduleError::NoHands);
        }
        let cycle = bye_cycle(entrants) as u128;
        let per_cycle = cycle
            .saturating_mul((entrants / SEATS) as u128)
            .saturating_mul(u128::from(hands_per_block));
        let blocks = u128::from(min_table_hands).div_ceil(per_cycle) * cycle;
        u32::try_from(blocks).map_err(|_| ScheduleError::TooManyBlocks)
    }

    pub fn new(entrants: usize, blocks: u32, seed: u64) -> Result<Self, ScheduleError> {
        if entrants < SEATS {
            return Err(ScheduleError::TooFewBots(entrants));
        }
        if blocks == 0 {
            return Err(ScheduleError::NoBlocks);
        }
        let byes = entrants % SEATS;
        let cycle = bye_cycle(entrants);
        if !(u64::from(blocks)).is_multiple_of(cycle as u64) {
            return Err(ScheduleError::IncompleteCycle {
                entrants,
                cycle,
                blocks,
            });
        }
        let mut rng = StdRng::seed_from_u64(seed);
        let mut roster: Vec<_> = (0..entrants).collect();
        roster.shuffle(&mut rng);
        Ok(Self {
            roster,
            byes,
            remaining_blocks: blocks,
            rng,
        })
    }
}

impl Iterator for Schedule {
    type Item = Block;

    fn next(&mut self) -> Option<Self::Item> {
        if self.remaining_blocks == 0 {
            return None;
        }
        self.remaining_blocks -= 1;
        let (byes, active) = self.roster.split_at(self.byes);
        let byes = byes.to_vec();
        let mut active = active.to_vec();
        active.shuffle(&mut self.rng);
        let (tables, remainder) = active.as_chunks::<SEATS>();
        debug_assert!(remainder.is_empty());
        let tables = tables.to_vec();
        self.roster.rotate_left(self.byes);
        Some(Block { tables, byes })
    }
}

fn bye_cycle(entrants: usize) -> usize {
    entrants / gcd(entrants, entrants % SEATS)
}

fn gcd(mut left: usize, mut right: usize) -> usize {
    while right != 0 {
        (left, right) = (right, left % right);
    }
    left
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_block_seats_the_active_field_and_reshuffles() {
        let blocks: Vec<_> = Schedule::new(12, 2, 42).unwrap().collect();
        assert_eq!(blocks.len(), 2);
        for block in &blocks {
            assert!(block.byes.is_empty());
            assert_eq!(block.tables.len(), 2);
            let mut entrants: Vec<_> = block.tables.iter().flatten().copied().collect();
            entrants.sort_unstable();
            assert_eq!(entrants, (0..12).collect::<Vec<_>>());
        }
        let opponents = |block: &Block| {
            let mut table = *block
                .tables
                .iter()
                .find(|table| table.contains(&0))
                .unwrap();
            table.sort_unstable();
            table
        };
        assert_ne!(opponents(&blocks[0]), opponents(&blocks[1]));
        assert_eq!(
            blocks,
            Schedule::new(12, 2, 42).unwrap().collect::<Vec<_>>()
        );
    }

    #[test]
    fn table_hand_targets_round_up_to_complete_bye_cycles() {
        assert_eq!(Schedule::blocks_for_target(30, 1_000, 2_000_000), Ok(400));
        assert_eq!(Schedule::blocks_for_target(50, 1_000, 2_000_000), Ok(250));
        assert_eq!(Schedule::blocks_for_target(53, 1_000, 2_000_000), Ok(265));
        assert_eq!(Schedule::blocks_for_target(7, 1_000, 7_001), Ok(14));
        assert_eq!(
            Schedule::blocks_for_target(6, 1, u64::MAX),
            Err(ScheduleError::TooManyBlocks)
        );
    }

    #[test]
    fn bye_cycles_give_every_entrant_the_same_number_of_hands() {
        for entrants in 7..24 {
            let byes_per_block = entrants % SEATS;
            let cycle = entrants / gcd(entrants, byes_per_block);
            let mut bye_counts = vec![0; entrants];
            for block in Schedule::new(entrants, cycle as u32, 42).unwrap() {
                assert_eq!(block.byes.len(), byes_per_block);
                let mut roster: Vec<_> = block
                    .tables
                    .iter()
                    .flatten()
                    .chain(&block.byes)
                    .copied()
                    .collect();
                roster.sort_unstable();
                assert_eq!(roster, (0..entrants).collect::<Vec<_>>());
                for entrant in block.byes {
                    bye_counts[entrant] += 1;
                }
            }
            assert_eq!(
                bye_counts,
                vec![byes_per_block * cycle / entrants; entrants]
            );
        }
    }
}
