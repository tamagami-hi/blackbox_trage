use std::num::NonZeroU32;

use crate::box_arbitrage::strategy::box_math::BOX_LEGS;
use crate::box_arbitrage::strategy::exit_math::{ClosingLeg, LadderLeg};
use crate::common::depth::{Side, walk_resting};
use crate::common::fees::{LegCharges, RateCard};
use crate::common::money::{Money, Price, Quantity};
use crate::dhan::feed_packets::{DEPTH_LEVELS, Depth, DepthSide, Ladder};
use crate::market_data::ContractTerms;

pub(crate) fn ladder(depth: &Depth, side: Side) -> Ladder {
    let mut levels = [DepthSide::default(); DEPTH_LEVELS];
    for (level, entry) in levels.iter_mut().zip(depth) {
        *level = match side {
            Side::Buy => entry.ask,
            Side::Sell => entry.bid,
        };
    }
    levels
}

pub(crate) fn ladders(
    quoted: &[Depth; BOX_LEGS],
    terms: &[ContractTerms; BOX_LEGS],
) -> [LadderLeg; BOX_LEGS] {
    std::array::from_fn(|at| LadderLeg {
        bids: ladder(&quoted[at], Side::Sell),
        asks: ladder(&quoted[at], Side::Buy),
        terms: terms[at],
    })
}

pub(crate) fn levels_of(leg: &LadderLeg, side: Side) -> &Ladder {
    match side {
        Side::Buy => &leg.asks,
        Side::Sell => &leg.bids,
    }
}

pub(crate) fn walked_limit(leg: &LadderLeg, side: Side, quantity: Quantity) -> Option<Price> {
    walk_resting(levels_of(leg, side), side, quantity)?.limit_price(leg.terms.tick_size_units)
}

pub(crate) fn deepest(resting: &Ladder) -> Option<Price> {
    resting
        .iter()
        .rev()
        .find(|level| level.is_available())
        .and_then(|found| Price::from_units(found.price_units?))
}

pub(crate) fn covered_limits(
    ladders: &[LadderLeg; BOX_LEGS],
    closing: &[ClosingLeg; BOX_LEGS],
    quantity: Quantity,
    cover: NonZeroU32,
) -> Option<[Price; BOX_LEGS]> {
    let covered = Quantity::from_units(quantity.units().checked_mul(cover.get())?)?;
    let [a, b, c, d]: [Option<Price>; BOX_LEGS] =
        std::array::from_fn(|at| walked_limit(&ladders[at], closing[at].side, covered));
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
