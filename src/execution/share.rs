use std::sync::Arc;

use crate::strategy::box_math::BOX_LEGS;
use crate::strategy::depth::Side;
use crate::strategy::money::{Money, Price, Quantity};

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
    pub(crate) rewinding: bool,
}

impl UnconfirmedBox {
    pub(crate) fn live_net(&self, touches: [Option<i64>; BOX_LEGS]) -> Option<Money> {
        touches
            .into_iter()
            .enumerate()
            .try_fold(self.expected_net, |net, (at, touch)| {
                net.sub(self.dearer_by(at, touch)?)
            })
    }

    fn dearer_by(&self, at: usize, touch: Option<i64>) -> Option<Money> {
        let remaining = self.quantity_units.saturating_sub(self.filled_units[at]);
        let priced = match Quantity::from_units(remaining) {
            None => Money::ZERO,
            Some(rest) => Money::of(Price::from_units(touch?)?, rest)?,
        };
        let now = self.turnover[at].add(priced)?;
        match self.sides[at] {
            Side::Buy => now.sub(self.reference_turnover[at]),
            Side::Sell => self.reference_turnover[at].sub(now),
        }
    }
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
#[path = "../../tests/execution/share.rs"]
mod tests;
