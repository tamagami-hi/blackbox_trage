use std::num::NonZeroU32;

use crate::box_arbitrage::strategy::box_math::{BOX_LEGS, LegQuote};
use crate::box_arbitrage::strategy::exit_math::ClosingLeg;
use crate::common::depth::walk;
use crate::common::fees::{LegCharges, RateCard};
use crate::common::money::{Money, Price, Quantity};

pub(crate) fn covered_limits(
    legs: &[LegQuote; BOX_LEGS],
    closing: &[ClosingLeg; BOX_LEGS],
    quantity: Quantity,
    cover: NonZeroU32,
) -> Option<[Price; BOX_LEGS]> {
    let covered = Quantity::from_units(quantity.units().checked_mul(cover.get())?)?;
    let [a, b, c, d]: [Option<Price>; BOX_LEGS] = std::array::from_fn(|at| {
        walk(&legs[at].depth, closing[at].side, covered)?
            .limit_price(legs[at].terms.tick_size_units)
    });
    Some([a?, b?, c?, d?])
}

pub(crate) fn at_limits(
    closing: &[ClosingLeg; BOX_LEGS],
    limits: [Price; BOX_LEGS],
    quantity: Quantity,
    card: &RateCard,
) -> Option<[ClosingLeg; BOX_LEGS]> {
    let mut worst = *closing;
    for (at, leg) in worst.iter_mut().enumerate() {
        let turnover = Money::of(limits[at], quantity)?;
        *leg = ClosingLeg {
            turnover,
            limit_price: limits[at],
            charges: LegCharges::of(card, leg.side, turnover)?.total,
            ..*leg
        };
    }
    Some(worst)
}

#[cfg(test)]
#[path = "../../../tests/box_arbitrage/margin/cover.rs"]
mod tests;
