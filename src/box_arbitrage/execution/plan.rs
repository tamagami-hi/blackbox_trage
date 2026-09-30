use super::orders::{EntryOrder, ExitOrder};
use super::records::{EntryIntent, ExitIntent, JournalledEstimate, LegIntent, Mode};
use crate::box_arbitrage::strategy::box_math::{BOX_LEGS, ExitReason, Role};
use crate::common::depth::Side;
use crate::common::money::{Price, Quantity};
use crate::control::profiles::OrderType;

pub(crate) fn entry_intent(intent: String, mode: Mode, order: &EntryOrder) -> EntryIntent {
    let proposal = &order.proposal;
    let legs: [LegIntent; BOX_LEGS] = std::array::from_fn(|at| {
        let leg = &proposal.legs[at];
        LegIntent {
            role: leg.role,
            side: leg.side,
            security_id: leg.security_id,
            limit_units: leg.limit.units(),
            quantity_units: proposal.quantity.units(),
            reference_turnover_units: leg.reference_turnover.units(),
        }
    });
    EntryIntent {
        intent,
        box_key: proposal.identity.box_key.clone(),
        mode,
        symbol: proposal.identity.symbol.clone(),
        expiry: proposal.identity.expiry.clone(),
        direction: proposal.direction,
        lower_strike_units: proposal.identity.lower_strike_units,
        upper_strike_units: proposal.identity.upper_strike_units,
        width_units: proposal.width_units,
        quantity_units: proposal.quantity.units(),
        legs,
        order_type: order.execution.order_type,
        validity: order.execution.validity,
        product: order.execution.product,
        buy_first: order.execution.buy_first_dispatch,
        leg_gap_ms: order.execution.leg_gap_ms,
        stock_option: proposal.identity.stock_option,
        margin_units: order.margin.amount.units(),
        margin_basis: order.margin.basis,
        cached_margin_units: Some(Box::new(order.margin.cached.units())),
        debit_units: proposal.debit.units(),
        gross_edge_units: proposal.gross_edge.units(),
        entry_charges_units: proposal.entry_charges.units(),
        exit_charge_estimate_units: proposal.exit_charge_estimate.units(),
        expected_net_units: proposal.expected_net.units(),
        rate_card_version: proposal.rate_card_version.label(),
        profile_revision: order.profile_revision,
        sources: order.sources.clone(),
        margin_estimate: order.margin.estimate.map(|estimate| JournalledEstimate {
            units: estimate.amount.units(),
            observed_at_ms: estimate.observed_at_ms,
        }),
    }
}

pub(crate) fn exit_intent(
    intent: String,
    attempt: u32,
    quantity: Quantity,
    order: &ExitOrder,
) -> ExitIntent {
    let legs: [LegIntent; BOX_LEGS] = std::array::from_fn(|at| {
        let leg = &order.closing[at];
        let limit = match order.reason {
            ExitReason::Drain => escalated(
                leg.limit_price,
                leg.side,
                order.basis.terms[at].tick_size_units,
                attempt,
            )
            .unwrap_or(leg.limit_price),
            _ => leg.limit_price,
        };
        LegIntent {
            role: Role::ORDER[at],
            side: leg.side,
            security_id: order.security_ids[at],
            limit_units: limit.units(),
            quantity_units: quantity.units(),
            reference_turnover_units: leg.turnover.units(),
        }
    });
    ExitIntent {
        intent,
        attempt,
        reason: order.reason,
        order_type: order.order_type,
        legs,
        closing_credit_units: order.closing_credit.units(),
        exit_charge_estimate_units: order.exit_charge_estimate.units(),
        net_pnl_units: order.net_pnl.units(),
        realisable_net_units: order.realisable_net.units(),
    }
}

pub(crate) const fn exit_order_type(configured: OrderType) -> OrderType {
    match configured {
        OrderType::AggressiveLimit => OrderType::AggressiveLimit,
        OrderType::Limit | OrderType::Market => OrderType::Limit,
    }
}

pub(crate) fn dispatch_order(legs: &[LegIntent; BOX_LEGS], buy_first: bool) -> [usize; BOX_LEGS] {
    let mut order = [0, 1, 2, 3];
    if buy_first {
        order.sort_by_key(|at| match legs[*at].side {
            Side::Buy => 0,
            Side::Sell => 1,
        });
    }
    order
}

pub(crate) fn priced_limit(
    walked: Price,
    side: Side,
    order_type: OrderType,
    allowance_ticks: u32,
    tick_units: i64,
) -> Option<Price> {
    if order_type != OrderType::AggressiveLimit {
        return Some(walked);
    }
    if tick_units <= 0 {
        return None;
    }
    let room = i64::from(allowance_ticks).checked_mul(tick_units)?;
    match side {
        Side::Buy => Price::from_units(walked.units().checked_add(room)?),
        Side::Sell => Price::from_units(walked.units().checked_sub(room)?.max(tick_units)),
    }
}

pub(crate) fn escalated(limit: Price, side: Side, tick_units: i64, attempt: u32) -> Option<Price> {
    if tick_units <= 0 {
        return Some(limit);
    }
    let room = i64::from(attempt.saturating_sub(1)).checked_mul(tick_units)?;
    match side {
        Side::Buy => Price::from_units(limit.units().checked_add(room)?),
        Side::Sell => Price::from_units(limit.units().checked_sub(room)?.max(tick_units)),
    }
}

#[cfg(test)]
#[path = "../../../tests/box_arbitrage/execution/plan.rs"]
mod tests;
