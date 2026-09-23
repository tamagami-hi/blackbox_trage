use std::collections::BTreeMap;

use super::records::LegIntent;
use crate::control::profiles::OrderType;
use crate::dhan_api::feed_packets::{DEPTH_LEVELS, Depth};
use crate::strategy::depth::Side;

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
pub(crate) struct Liquidity {
    consumed: BTreeMap<(i32, Side), u32>,
}

impl Liquidity {
    /// `order_type` decides what the limit on the leg means. At a limit it is a
    /// price the fill may not cross, and the walk stops at the first level worse
    /// than it. At market the leg's price is a reference, not a bound: the walk
    /// takes every resting level the book offers until the quantity is filled.
    ///
    /// The market walk is still bounded by the five levels Dhan publishes, so a
    /// drain into a book too thin to absorb it fills partially and cancels the
    /// remainder, exactly as it would at a limit. What it does not do is refuse a
    /// level for being expensive, which is the whole point of a forced close.
    pub(crate) fn take(
        &mut self,
        depth: &Depth,
        leg: &LegIntent,
        order_type: OrderType,
    ) -> PaperOutcome {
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
            if order_type == OrderType::Limit
                && !within_limit(leg.side, price_units, leg.limit_units)
            {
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
#[path = "../../tests/execution/paper.rs"]
mod tests;
