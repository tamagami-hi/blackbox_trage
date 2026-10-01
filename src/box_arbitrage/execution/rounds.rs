use std::cmp::Ordering;

use crate::box_arbitrage::strategy::box_math::BOX_LEGS;
use crate::common::depth::Side;
use crate::dhan::feed_packets::Depth;

const PARTNER: [usize; BOX_LEGS] = [1, 0, 3, 2];
const STRIKE: [usize; BOX_LEGS] = [0, 1, 1, 0];
const STRIKES: usize = 2;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Phase {
    Opening,
    Closing,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct LegView {
    pub(crate) side: Side,
    pub(crate) held: u32,
    pub(crate) remaining: u32,
    pub(crate) working: bool,
    pub(crate) sendable: bool,
    pub(crate) failed: bool,
    pub(crate) available: u64,
}

pub(crate) fn covered(legs: &[LegView; BOX_LEGS], at: usize, phase: Phase) -> bool {
    let leg = &legs[at];
    if leg.side == Side::Buy {
        return true;
    }
    let partner = &legs[PARTNER[at]];
    match phase {
        Phase::Opening => u64::from(partner.held) >= u64::from(leg.held) + u64::from(leg.remaining),
        Phase::Closing => leg.held.saturating_sub(leg.remaining) >= partner.held,
    }
}

fn harder(legs: &[LegView; BOX_LEGS], left: usize, right: usize) -> Ordering {
    let ratio_left = u128::from(legs[left].available) * u128::from(legs[right].remaining);
    let ratio_right = u128::from(legs[right].available) * u128::from(legs[left].remaining);
    ratio_left.cmp(&ratio_right)
}

pub(crate) fn round(legs: &[LegView; BOX_LEGS], phase: Phase) -> Vec<usize> {
    let mut busy = [false; STRIKES];
    for (at, leg) in legs.iter().enumerate() {
        if leg.working {
            busy[STRIKE[at]] = true;
        }
    }
    let mut eligible: Vec<usize> = (0..BOX_LEGS)
        .filter(|at| {
            let leg = &legs[*at];
            leg.sendable && !leg.working && leg.remaining > 0 && covered(legs, *at, phase)
        })
        .collect();
    eligible.sort_by(|left, right| {
        legs[*left]
            .failed
            .cmp(&legs[*right].failed)
            .then_with(|| (legs[*left].side == Side::Buy).cmp(&(legs[*right].side == Side::Buy)))
            .then_with(|| harder(legs, *left, *right))
            .then(left.cmp(right))
    });
    let mut picked = Vec::with_capacity(STRIKES);
    for at in eligible {
        if !busy[STRIKE[at]] {
            busy[STRIKE[at]] = true;
            picked.push(at);
        }
    }
    picked.sort_by(|left, right| harder(legs, *left, *right).then(left.cmp(right)));
    picked
}

pub(crate) fn within_limit(depth: &Depth, side: Side, limit_units: i64) -> u64 {
    depth
        .iter()
        .map(|level| match side {
            Side::Buy => level.ask,
            Side::Sell => level.bid,
        })
        .filter(|resting| {
            resting.price_units.is_some_and(|price| match side {
                Side::Buy => price <= limit_units,
                Side::Sell => price >= limit_units,
            })
        })
        .map(|resting| u64::from(resting.quantity))
        .sum()
}

#[cfg(test)]
#[path = "../../../tests/box_arbitrage/execution/rounds.rs"]
mod tests;
