use serde::{Deserialize, Serialize};

use super::box_math::{BOX_LEGS, LegQuote, OpenBox, Role, Unavailable, net_debit, signed_payoff};
use crate::common::depth::{Side, walk, walk_resting};
use crate::common::fees::{LegCharges, RateCard};
use crate::common::money::{Money, Price, Rate, Rounding, sum};
use crate::dhan::depth_packets::DeepLevels;
use crate::market_data::ContractTerms;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum FloorBasis {
    RealisableNet,
    Net,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct ExitPolicy {
    pub(crate) convergence_floor: Money,
    pub(crate) convergence_fraction: Rate,
    pub(crate) profit_capture_fraction: Rate,
    pub(crate) minimum_capture_fraction: Rate,
    pub(crate) minimum_exit_net: Money,
    pub(crate) exit_slippage: Money,
    pub(crate) floor_basis: FloorBasis,
    pub(crate) depth_cover: Option<std::num::NonZeroU32>,
    pub(crate) twenty_level_walk: bool,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ExitReason {
    EdgeConverged,
    ProfitCapture,
    ExpirySafety,
    Drain,
    Manual,
}

impl ExitReason {
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::EdgeConverged => "EDGE_CONVERGED",
            Self::ProfitCapture => "PROFIT_CAPTURE",
            Self::ExpirySafety => "EXPIRY_SAFETY",
            Self::Drain => "DRAIN",
            Self::Manual => "MANUAL",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Forced {
    No,
    ExpirySafety,
    Drain,
    Manual,
}

impl Forced {
    const fn reason(self) -> Option<ExitReason> {
        match self {
            Self::No => None,
            Self::ExpirySafety => Some(ExitReason::ExpirySafety),
            Self::Drain => Some(ExitReason::Drain),
            Self::Manual => Some(ExitReason::Manual),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct ClosingLeg {
    pub(crate) side: Side,
    pub(crate) turnover: Money,
    pub(crate) limit_price: Price,
    pub(crate) charges: Money,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct ExitEconomics {
    pub(crate) closing_credit: Money,
    pub(crate) gross_pnl: Money,
    pub(crate) net_pnl: Money,
    pub(crate) realisable_net: Money,
    pub(crate) floor_net: Money,
    pub(crate) remaining_edge: Money,
    pub(crate) captured_edge: Money,
    pub(crate) convergence_threshold: Money,
    pub(crate) profit_target: Money,
    pub(crate) exit_charge_estimate: Money,
    pub(crate) reason: Option<ExitReason>,
}

pub(crate) fn plan_exit(
    position: &OpenBox,
    legs: &[LegQuote; BOX_LEGS],
    card: &RateCard,
) -> Result<[ClosingLeg; BOX_LEGS], Unavailable> {
    let close = |index: usize, role: Role| -> Result<ClosingLeg, Unavailable> {
        let side = role.entry_side(position.direction).reversed();
        let summary = walk(&legs[index].depth, side, position.quantity)
            .ok_or(Unavailable::InsufficientDepth(role))?;
        Ok(ClosingLeg {
            side,
            turnover: summary.turnover,
            limit_price: summary
                .limit_price(legs[index].terms.tick_size_units)
                .ok_or(Unavailable::Overflow)?,
            charges: LegCharges::of(card, side, summary.turnover)
                .ok_or(Unavailable::UnpricedCharges)?
                .total,
        })
    };

    Ok([
        close(0, Role::LowerCall)?,
        close(1, Role::UpperCall)?,
        close(2, Role::UpperPut)?,
        close(3, Role::LowerPut)?,
    ])
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct DeepLeg {
    pub(crate) bids: DeepLevels,
    pub(crate) asks: DeepLevels,
    pub(crate) terms: ContractTerms,
}

pub(crate) fn plan_exit_deep(
    position: &OpenBox,
    legs: &[DeepLeg; BOX_LEGS],
    card: &RateCard,
) -> Result<[ClosingLeg; BOX_LEGS], Unavailable> {
    let close = |index: usize, role: Role| -> Result<ClosingLeg, Unavailable> {
        let side = role.entry_side(position.direction).reversed();
        let resting = match side {
            Side::Buy => &legs[index].asks,
            Side::Sell => &legs[index].bids,
        };
        let walked = walk_resting(resting, side, position.quantity)
            .ok_or(Unavailable::InsufficientDepth(role))?;
        Ok(ClosingLeg {
            side,
            turnover: walked.turnover,
            limit_price: walked
                .limit_price(legs[index].terms.tick_size_units)
                .ok_or(Unavailable::Overflow)?,
            charges: LegCharges::of(card, side, walked.turnover)
                .ok_or(Unavailable::UnpricedCharges)?
                .total,
        })
    };

    Ok([
        close(0, Role::LowerCall)?,
        close(1, Role::UpperCall)?,
        close(2, Role::UpperPut)?,
        close(3, Role::LowerPut)?,
    ])
}

pub(crate) fn evaluate_exit(
    position: &OpenBox,
    closing: &[ClosingLeg; BOX_LEGS],
    policy: &ExitPolicy,
    forced: Forced,
) -> Result<ExitEconomics, Unavailable> {
    let closing_credit = net_debit(closing.iter().map(|leg| (leg.side, leg.turnover)))
        .and_then(Money::negated)
        .ok_or(Unavailable::Overflow)?;
    let exit_charge_estimate =
        sum(closing.iter().map(|leg| leg.charges)).ok_or(Unavailable::Overflow)?;

    let gross_pnl = closing_credit
        .sub(position.filled_debit)
        .ok_or(Unavailable::Overflow)?;
    let net_pnl = gross_pnl
        .sub(position.entry_charges_incurred)
        .ok_or(Unavailable::Overflow)?
        .sub(exit_charge_estimate)
        .ok_or(Unavailable::Overflow)?;
    let realisable_net = net_pnl
        .sub(policy.exit_slippage)
        .ok_or(Unavailable::Overflow)?;
    let floor_net = match policy.floor_basis {
        FloorBasis::RealisableNet => realisable_net,
        FloorBasis::Net => net_pnl,
    };

    let remaining_edge = signed_payoff(position.direction, position.width_units, position.quantity)
        .ok_or(Unavailable::Overflow)?
        .sub(closing_credit)
        .ok_or(Unavailable::Overflow)?;
    let captured_edge = position
        .gross_edge_at_entry
        .sub(remaining_edge)
        .ok_or(Unavailable::Overflow)?;

    let convergence_threshold = position
        .expected_net_at_entry
        .scaled(policy.convergence_fraction, Rounding::Paise)
        .ok_or(Unavailable::Overflow)?
        .larger_of(policy.convergence_floor);
    let profit_target = position
        .expected_net_at_entry
        .scaled(policy.profit_capture_fraction, Rounding::Paise)
        .ok_or(Unavailable::Overflow)?;

    let floor_passes = net_pnl.is_positive() && floor_net >= policy.minimum_exit_net;
    let reason = if floor_passes && remaining_edge <= convergence_threshold {
        Some(ExitReason::EdgeConverged)
    } else if floor_passes
        && (floor_net >= profit_target
            || captured_fraction_at_least(
                captured_edge,
                position.gross_edge_at_entry,
                policy.minimum_capture_fraction,
            ))
    {
        Some(ExitReason::ProfitCapture)
    } else {
        forced.reason()
    };

    Ok(ExitEconomics {
        closing_credit,
        gross_pnl,
        net_pnl,
        realisable_net,
        floor_net,
        remaining_edge,
        captured_edge,
        convergence_threshold,
        profit_target,
        exit_charge_estimate,
        reason,
    })
}

pub(crate) fn captured_fraction_at_least(
    captured_edge: Money,
    gross_edge_at_entry: Money,
    minimum: Rate,
) -> bool {
    let Some(denominator) = gross_edge_at_entry.magnitude() else {
        return false;
    };
    if denominator == Money::ZERO {
        return false;
    }
    let left = captured_edge.units().checked_mul(minimum.denominator());
    let right = minimum.numerator().checked_mul(denominator.units());
    matches!((left, right), (Some(left), Some(right)) if left >= right)
}

#[cfg(test)]
#[path = "../../../tests/box_arbitrage/strategy/exit_math.rs"]
mod tests;
