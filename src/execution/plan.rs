use super::orders::{EntryOrder, ExitOrder};
use super::records::{EntryIntent, ExitIntent, LegIntent, Mode};
use crate::control::profiles::OrderType;
use crate::strategy::box_math::{BOX_LEGS, ExitReason, Role};
use crate::strategy::depth::Side;
use crate::strategy::money::Quantity;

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
        margin_units: order.margin.amount.units(),
        margin_basis: order.margin.basis,
        debit_units: proposal.debit.units(),
        gross_edge_units: proposal.gross_edge.units(),
        entry_charges_units: proposal.entry_charges.units(),
        exit_charge_estimate_units: proposal.exit_charge_estimate.units(),
        expected_net_units: proposal.expected_net.units(),
        rate_card_version: proposal.rate_card_version.to_owned(),
        profile_revision: order.profile_revision,
    }
}

pub(crate) fn exit_intent(
    intent: String,
    attempt: u32,
    quantity: Quantity,
    order: &ExitOrder,
) -> ExitIntent {
    let legs: [LegIntent; BOX_LEGS] = std::array::from_fn(|at| LegIntent {
        role: Role::ORDER[at],
        side: order.closing[at].side,
        security_id: order.security_ids[at],
        limit_units: order.closing[at].limit_price.units(),
        quantity_units: quantity.units(),
        reference_turnover_units: order.closing[at].turnover.units(),
    });
    ExitIntent {
        intent,
        attempt,
        reason: order.reason,
        order_type: exit_order_type(order.reason),
        legs,
        closing_credit_units: order.closing_credit.units(),
        exit_charge_estimate_units: order.exit_charge_estimate.units(),
        net_pnl_units: order.net_pnl.units(),
        realisable_net_units: order.realisable_net.units(),
    }
}

/// A drain is the forced close of the 15:20-15:30 window: every open position goes,
/// profitable or not, and an exit that can simply fail to fill does not close anything.
/// So a drain goes to market and every other exit stays at its computed limit. The limit
/// is still journaled on a drain leg — it is what the box was worth when the decision was
/// taken, and `place` still sends it as `price`, which the broker may or may not require
/// for a `MARKET` order (§3 of the order-API document's open questions).
pub(crate) const fn exit_order_type(reason: ExitReason) -> OrderType {
    match reason {
        ExitReason::Drain => OrderType::Market,
        ExitReason::EdgeConverged | ExitReason::ProfitCapture | ExitReason::ExpirySafety => {
            OrderType::Limit
        }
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

#[cfg(test)]
#[path = "../../tests/execution/plan.rs"]
mod tests;
