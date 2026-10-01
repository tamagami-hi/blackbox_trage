use std::sync::Arc;

use crate::box_arbitrage::strategy::box_math::BOX_LEGS;
use crate::common::depth::Side;
use crate::common::fees::{LegCharges, RateCard};
use crate::common::money::{Money, Price, Quantity};

pub(crate) const PERCENT: i128 = 100;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct UnconfirmedBox {
    pub(crate) intent: Arc<str>,
    pub(crate) security_ids: [i32; BOX_LEGS],
    pub(crate) sides: [Side; BOX_LEGS],
    pub(crate) quantity_units: u32,
    pub(crate) filled_units: [u32; BOX_LEGS],
    pub(crate) turnover: [Money; BOX_LEGS],
    pub(crate) reference_turnover: [Money; BOX_LEGS],
    pub(crate) expected_net: Money,
    pub(crate) entry_gate: Money,
    pub(crate) card: RateCard,
    pub(crate) tick_units: i64,
    pub(crate) opened_at_ms: i64,
    pub(crate) rewinding: bool,
    pub(crate) awaiting_retry: bool,
    pub(crate) retries: u32,
    pub(crate) retry_paused_until_ms: Option<i64>,
}

impl UnconfirmedBox {
    pub(crate) fn remaining_units(&self, at: usize) -> u32 {
        self.quantity_units.saturating_sub(self.filled_units[at])
    }

    pub(crate) fn live_net(&self, touches: [Option<i64>; BOX_LEGS]) -> Option<Money> {
        let rest: [Option<Money>; BOX_LEGS] =
            std::array::from_fn(|at| match Quantity::from_units(self.remaining_units(at)) {
                None => Some(Money::ZERO),
                Some(rest) => Money::of(Price::from_units(touches[at]?)?, rest),
            });
        self.net_with(rest)
    }

    pub(crate) fn retry_net(&self, walked: [Option<Money>; BOX_LEGS]) -> Option<Money> {
        let rest: [Option<Money>; BOX_LEGS] = std::array::from_fn(|at| {
            if self.remaining_units(at) == 0 {
                Some(Money::ZERO)
            } else {
                walked[at]
            }
        });
        self.net_with(rest)
    }

    pub(crate) fn rewind_loss(&self, exits: [Option<i64>; BOX_LEGS]) -> Option<Money> {
        (0..BOX_LEGS).try_fold(Money::ZERO, |loss, at| {
            let Some(filled) = Quantity::from_units(self.filled_units[at]) else {
                return Some(loss);
            };
            let side = self.sides[at];
            let paid = self.turnover[at];
            let reversed = Money::of(Price::from_units(exits[at]?)?, filled)?;
            let moved = match side {
                Side::Buy => paid.sub(reversed)?,
                Side::Sell => reversed.sub(paid)?,
            };
            let entered = LegCharges::of(&self.card, side, paid)?.total;
            let unwound = LegCharges::of(&self.card, side.reversed(), reversed)?.total;
            loss.add(moved)?.add(entered)?.add(unwound)
        })
    }

    pub(crate) fn loss_over_limit(&self, exits: [Option<i64>; BOX_LEGS]) -> Option<Money> {
        self.rewind_loss(exits)
            .filter(|loss| *loss > self.expected_net)
    }

    pub(crate) fn clears_retry_floor(&self, net: Money, retry_percent: u32) -> Option<bool> {
        Some(holds(net, self.expected_net, retry_percent)? && net >= self.entry_gate)
    }

    fn net_with(&self, rest: [Option<Money>; BOX_LEGS]) -> Option<Money> {
        rest.into_iter()
            .enumerate()
            .try_fold(self.expected_net, |net, (at, priced)| {
                net.sub(self.dearer_by(at, priced?)?)
            })
    }

    fn dearer_by(&self, at: usize, priced: Money) -> Option<Money> {
        let now = self.turnover[at].add(priced)?;
        match self.sides[at] {
            Side::Buy => now.sub(self.reference_turnover[at]),
            Side::Sell => self.reference_turnover[at].sub(now),
        }
    }
}

pub(crate) fn holds(net: Money, expected: Money, percent: u32) -> Option<bool> {
    if expected <= Money::ZERO {
        return None;
    }
    let kept = net.units().checked_mul(PERCENT)?;
    let line = expected.units().checked_mul(i128::from(percent))?;
    Some(kept >= line)
}

pub(crate) fn at_or_below(net: Money, expected: Money, percent: u32) -> Option<bool> {
    if expected <= Money::ZERO {
        return None;
    }
    let left = net.units().checked_mul(PERCENT)?;
    let line = expected.units().checked_mul(i128::from(percent))?;
    Some(left <= line)
}

#[cfg(test)]
#[path = "../../../tests/box_arbitrage/execution/share.rs"]
mod tests;
