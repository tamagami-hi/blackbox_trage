use serde::{Deserialize, Serialize};

use crate::common::depth::{Side, SideSummary, walk};
use crate::common::fees::{LegCharges, RateCard, RateCardVersion};
use crate::common::money::{Money, Price, Quantity, Rate, Rounding, sum};
use crate::dhan::feed_packets::Depth;
use crate::market_data::ContractTerms;

pub(crate) const BOX_LEGS: usize = 4;

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Direction {
    Long,
    Short,
}

impl Direction {
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Long => "long",
            Self::Short => "short",
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Role {
    LowerCall,
    UpperCall,
    UpperPut,
    LowerPut,
}

impl Role {
    pub(crate) const ORDER: [Self; BOX_LEGS] = [
        Self::LowerCall,
        Self::UpperCall,
        Self::UpperPut,
        Self::LowerPut,
    ];

    pub(crate) const fn entry_side(self, direction: Direction) -> Side {
        let bought_when_long = matches!(self, Self::LowerCall | Self::UpperPut);
        match direction {
            Direction::Long if bought_when_long => Side::Buy,
            Direction::Short if !bought_when_long => Side::Buy,
            _ => Side::Sell,
        }
    }

    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::LowerCall => "K1 CE",
            Self::UpperCall => "K2 CE",
            Self::UpperPut => "K2 PE",
            Self::LowerPut => "K1 PE",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct LegQuote {
    pub(crate) depth: Depth,
    pub(crate) terms: ContractTerms,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct BoxRequest<'quotes> {
    pub(crate) legs: &'quotes [LegQuote; BOX_LEGS],
    pub(crate) lower_strike_units: i64,
    pub(crate) upper_strike_units: i64,
    pub(crate) direction: Direction,
    pub(crate) lot_multiplier: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Unavailable {
    StrikesNotAscending,
    MismatchedTerms,
    UnusableQuantity,
    InsufficientDepth(Role),
    UnpricedCharges,
    Overflow,
}

impl Unavailable {
    pub(crate) fn label(self) -> String {
        match self {
            Self::StrikesNotAscending => "strikes not ascending".to_owned(),
            Self::MismatchedTerms => "legs disagree on lot or tick".to_owned(),
            Self::UnusableQuantity => "quantity is zero or overflows".to_owned(),
            Self::InsufficientDepth(role) => format!("insufficient depth on {}", role.label()),
            Self::UnpricedCharges => "charges could not be priced".to_owned(),
            Self::Overflow => "arithmetic overflow".to_owned(),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct LegPlan {
    pub(crate) role: Role,
    pub(crate) side: Side,
    pub(crate) summary: SideSummary,
    pub(crate) limit_price: Price,
    pub(crate) entry_charges: LegCharges,
    pub(crate) exit_charge_estimate: LegCharges,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct EntryBudgets {
    pub(crate) entry_slippage: Money,
    pub(crate) exit_slippage: Money,
    pub(crate) safety_buffer: Money,
    pub(crate) entry_gate: Money,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct EntryEconomics {
    pub(crate) direction: Direction,
    pub(crate) quantity: Quantity,
    pub(crate) width_units: i64,
    pub(crate) legs: [LegPlan; BOX_LEGS],
    pub(crate) debit: Money,
    pub(crate) gross_edge: Money,
    pub(crate) entry_charges: Money,
    pub(crate) exit_charge_estimate: Money,
    pub(crate) expected_net: Money,
    pub(crate) rate_card_version: RateCardVersion,
}

impl EntryEconomics {
    pub(crate) fn authorises_entry(&self, entry_gate: Money) -> bool {
        self.expected_net >= entry_gate
    }
}

pub(crate) fn expected_net(
    gross_edge: Money,
    entry_charges: Money,
    exit_charge_estimate: Money,
    budgets: &EntryBudgets,
) -> Option<Money> {
    gross_edge
        .sub(entry_charges)?
        .sub(exit_charge_estimate)?
        .sub(budgets.entry_slippage)?
        .sub(budgets.exit_slippage)?
        .sub(budgets.safety_buffer)
}

pub(crate) fn expected_net_after_fill(
    gross_edge_at_entry: Money,
    entry_charges_incurred: Money,
    exit_charge_estimate: Money,
    budgets: &EntryBudgets,
) -> Option<Money> {
    gross_edge_at_entry
        .sub(entry_charges_incurred)?
        .sub(exit_charge_estimate)?
        .sub(budgets.exit_slippage)?
        .sub(budgets.safety_buffer)
}

pub(crate) fn signed_payoff(
    direction: Direction,
    width_units: i64,
    quantity: Quantity,
) -> Option<Money> {
    let width = Price::from_units(width_units)?;
    let payoff = Money::of(width, quantity)?;
    match direction {
        Direction::Long => Some(payoff),
        Direction::Short => payoff.negated(),
    }
}

pub(crate) fn evaluate_entry(
    request: &BoxRequest,
    card: &RateCard,
    budgets: &EntryBudgets,
) -> Result<EntryEconomics, Unavailable> {
    let width_units = request
        .upper_strike_units
        .checked_sub(request.lower_strike_units)
        .ok_or(Unavailable::Overflow)?;
    if width_units <= 0 {
        return Err(Unavailable::StrikesNotAscending);
    }

    let terms = request.legs[0].terms;
    if request.legs.iter().any(|leg| leg.terms != terms) {
        return Err(Unavailable::MismatchedTerms);
    }
    let quantity = Quantity::from_lots(terms.lot_size, request.lot_multiplier)
        .ok_or(Unavailable::UnusableQuantity)?;

    let plan = |index: usize, role: Role| -> Result<LegPlan, Unavailable> {
        let leg = &request.legs[index];
        let side = role.entry_side(request.direction);
        let summary =
            walk(&leg.depth, side, quantity).ok_or(Unavailable::InsufficientDepth(role))?;
        Ok(LegPlan {
            role,
            side,
            limit_price: summary
                .limit_price(leg.terms.tick_size_units)
                .ok_or(Unavailable::Overflow)?,
            entry_charges: LegCharges::of(card, side, summary.turnover)
                .ok_or(Unavailable::UnpricedCharges)?,
            exit_charge_estimate: LegCharges::of(card, side.reversed(), summary.turnover)
                .ok_or(Unavailable::UnpricedCharges)?,
            summary,
        })
    };

    let legs = [
        plan(0, Role::LowerCall)?,
        plan(1, Role::UpperCall)?,
        plan(2, Role::UpperPut)?,
        plan(3, Role::LowerPut)?,
    ];

    let debit = net_debit(legs.iter().map(|leg| (leg.side, leg.summary.turnover)))
        .ok_or(Unavailable::Overflow)?;
    let gross_edge = signed_payoff(request.direction, width_units, quantity)
        .ok_or(Unavailable::Overflow)?
        .sub(debit)
        .ok_or(Unavailable::Overflow)?;
    let entry_charges =
        sum(legs.iter().map(|leg| leg.entry_charges.total)).ok_or(Unavailable::Overflow)?;
    let exit_charge_estimate =
        sum(legs.iter().map(|leg| leg.exit_charge_estimate.total)).ok_or(Unavailable::Overflow)?;

    Ok(EntryEconomics {
        direction: request.direction,
        quantity,
        width_units,
        legs,
        debit,
        gross_edge,
        entry_charges,
        exit_charge_estimate,
        expected_net: expected_net(gross_edge, entry_charges, exit_charge_estimate, budgets)
            .ok_or(Unavailable::Overflow)?,
        rate_card_version: card.version,
    })
}

pub(crate) fn net_debit(legs: impl IntoIterator<Item = (Side, Money)>) -> Option<Money> {
    legs.into_iter()
        .try_fold(Money::ZERO, |debit, (side, turnover)| match side {
            Side::Buy => debit.add(turnover),
            Side::Sell => debit.sub(turnover),
        })
}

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
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct OpenBox {
    pub(crate) direction: Direction,
    pub(crate) width_units: i64,
    pub(crate) quantity: Quantity,
    pub(crate) filled_debit: Money,
    pub(crate) gross_edge_at_entry: Money,
    pub(crate) expected_net_at_entry: Money,
    pub(crate) entry_charges_incurred: Money,
}

impl OpenBox {
    pub(crate) fn established(economics: &EntryEconomics, budgets: &EntryBudgets) -> Option<Self> {
        Some(Self {
            direction: economics.direction,
            width_units: economics.width_units,
            quantity: economics.quantity,
            filled_debit: economics.debit,
            gross_edge_at_entry: economics.gross_edge,
            expected_net_at_entry: expected_net_after_fill(
                economics.gross_edge,
                economics.entry_charges,
                economics.exit_charge_estimate,
                budgets,
            )?,
            entry_charges_incurred: economics.entry_charges,
        })
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ExitReason {
    EdgeConverged,
    ProfitCapture,
    ExpirySafety,
    Drain,
}

impl ExitReason {
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::EdgeConverged => "EDGE_CONVERGED",
            Self::ProfitCapture => "PROFIT_CAPTURE",
            Self::ExpirySafety => "EXPIRY_SAFETY",
            Self::Drain => "DRAIN",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Forced {
    No,
    ExpirySafety,
    Drain,
}

impl Forced {
    const fn reason(self) -> Option<ExitReason> {
        match self {
            Self::No => None,
            Self::ExpirySafety => Some(ExitReason::ExpirySafety),
            Self::Drain => Some(ExitReason::Drain),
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

pub(crate) fn realised_net(
    entry_debit: Money,
    exit_credit: Money,
    charges_incurred: Money,
) -> Option<Money> {
    exit_credit.sub(entry_debit)?.sub(charges_incurred)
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
#[path = "../../../tests/box_arbitrage/strategy/box_math.rs"]
mod tests;
