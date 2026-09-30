use std::collections::BTreeMap;

use super::records::LegIntent;
use crate::common::depth::Side;
use crate::dhan::feed_packets::{DEPTH_LEVELS, Depth};

pub(crate) const FILL_MODEL: &str = "depth-at-arrival-no-haircut-uncalibrated";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct PaperFill {
    pub(crate) price_units: i64,
    pub(crate) quantity_units: u32,
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct PaperOutcome {
    pub(crate) allocations: [Option<PaperFill>; DEPTH_LEVELS],
    pub(crate) filled_units: u32,
}

impl PaperOutcome {
    pub(crate) fn fills(&self) -> impl Iterator<Item = &PaperFill> {
        self.allocations.iter().flatten()
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct PaperBooks {
    consumed: BTreeMap<(i32, Side), (Depth, u32)>,
}

impl PaperBooks {
    pub(crate) fn consumed_on(&self, security_id: i32, side: Side, depth: &Depth) -> u32 {
        self.consumed
            .get(&(security_id, side))
            .filter(|(seen, _)| seen == depth)
            .map_or(0, |(_, units)| *units)
    }

    pub(crate) fn absorb(&mut self, liquidity: &Liquidity, legs: &[(LegIntent, Depth)]) {
        for (leg, depth) in legs {
            let units = liquidity.consumed_of(leg.security_id, leg.side);
            if units > 0 {
                self.consumed
                    .insert((leg.security_id, leg.side), (*depth, units));
            }
        }
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Liquidity {
    consumed: BTreeMap<(i32, Side), u32>,
}

impl Liquidity {
    pub(crate) fn taken(already: impl IntoIterator<Item = (i32, Side, u32)>) -> Self {
        let mut consumed = BTreeMap::new();
        for (security_id, side, units) in already {
            if units > 0 {
                consumed.insert((security_id, side), units);
            }
        }
        Self { consumed }
    }

    pub(crate) fn consumed_of(&self, security_id: i32, side: Side) -> u32 {
        self.consumed
            .get(&(security_id, side))
            .copied()
            .unwrap_or(0)
    }

    pub(crate) fn take(&mut self, depth: &Depth, leg: &LegIntent) -> PaperOutcome {
        let resting_book = (leg.security_id, leg.side);
        let mut skip = self.consumed.get(&resting_book).copied().unwrap_or(0);
        let mut outstanding = leg.quantity_units;
        let mut outcome = PaperOutcome::default();

        for (level, entry) in depth.iter().enumerate() {
            if outstanding == 0 {
                break;
            }
            let resting = match leg.side {
                Side::Buy => entry.ask,
                Side::Sell => entry.bid,
            };
            if !resting.is_available() {
                continue;
            }
            let Some(price_units) = resting.price_units else {
                continue;
            };
            if !within_limit(leg.side, price_units, leg.limit_units) {
                break;
            }
            let mut available = resting.quantity;
            if skip > 0 {
                let ignored = skip.min(available);
                skip -= ignored;
                available -= ignored;
            }
            if available == 0 {
                continue;
            }
            let taken = available.min(outstanding);
            outcome.allocations[level] = Some(PaperFill {
                price_units,
                quantity_units: taken,
            });
            outcome.filled_units += taken;
            outstanding -= taken;
        }

        if outcome.filled_units > 0 {
            let owned = self.consumed.entry(resting_book).or_insert(0);
            *owned = owned.saturating_add(outcome.filled_units);
        }
        outcome
    }
}

const fn within_limit(side: Side, price_units: i64, limit_units: i64) -> bool {
    match side {
        Side::Buy => price_units <= limit_units,
        Side::Sell => price_units >= limit_units,
    }
}

#[cfg(test)]
#[path = "../../../tests/box_arbitrage/execution/paper.rs"]
mod tests;
