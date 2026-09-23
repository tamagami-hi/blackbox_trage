use super::records::{EntryIntent, ExitIntent, LegIntent, MarginBasis, Mode};
use crate::control::profiles::ExecutionSettings;
use crate::strategy::box_math::{
    BOX_LEGS, ClosingLeg, EntryEconomics, ExitEconomics, ExitReason, OpenBox, Role,
};
use crate::strategy::money::Money;

#[derive(Clone, Debug)]
pub(crate) struct BoxIdentity {
    pub(crate) box_key: String,
    pub(crate) symbol: String,
    pub(crate) expiry: String,
    pub(crate) lower_strike_units: i64,
    pub(crate) upper_strike_units: i64,
    pub(crate) security_ids: [i32; BOX_LEGS],
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct MarginHold {
    pub(crate) amount: Money,
    pub(crate) basis: MarginBasis,
}

pub(crate) fn entry_intent(
    intent: String,
    mode: Mode,
    identity: &BoxIdentity,
    economics: &EntryEconomics,
    margin: MarginHold,
    execution: &ExecutionSettings,
    profile_revision: Option<u64>,
) -> EntryIntent {
    let legs: [LegIntent; BOX_LEGS] = std::array::from_fn(|at| {
        let leg = &economics.legs[at];
        LegIntent {
            role: leg.role,
            side: leg.side,
            security_id: identity.security_ids[at],
            limit_units: leg.limit_price.units(),
            quantity_units: economics.quantity.units(),
            reference_turnover_units: leg.summary.turnover.units(),
        }
    });
    EntryIntent {
        intent,
        box_key: identity.box_key.clone(),
        mode,
        symbol: identity.symbol.clone(),
        expiry: identity.expiry.clone(),
        direction: economics.direction,
        lower_strike_units: identity.lower_strike_units,
        upper_strike_units: identity.upper_strike_units,
        width_units: economics.width_units,
        quantity_units: economics.quantity.units(),
        legs,
        order_type: execution.order_type,
        validity: execution.validity,
        product: execution.product,
        buy_first: execution.buy_first_dispatch,
        margin_units: margin.amount.units(),
        margin_basis: margin.basis,
        debit_units: economics.debit.units(),
        gross_edge_units: economics.gross_edge.units(),
        entry_charges_units: economics.entry_charges.units(),
        exit_charge_estimate_units: economics.exit_charge_estimate.units(),
        expected_net_units: economics.expected_net.units(),
        rate_card_version: economics.rate_card_version.to_owned(),
        profile_revision,
    }
}

pub(crate) fn exit_intent(
    intent: String,
    attempt: u32,
    identity: &BoxIdentity,
    position: &OpenBox,
    closing: &[ClosingLeg; BOX_LEGS],
    economics: &ExitEconomics,
    reason: ExitReason,
) -> ExitIntent {
    let legs: [LegIntent; BOX_LEGS] = std::array::from_fn(|at| LegIntent {
        role: Role::ORDER[at],
        side: closing[at].side,
        security_id: identity.security_ids[at],
        limit_units: closing[at].limit_price.units(),
        quantity_units: position.quantity.units(),
        reference_turnover_units: closing[at].turnover.units(),
    });
    ExitIntent {
        intent,
        attempt,
        reason,
        legs,
        closing_credit_units: economics.closing_credit.units(),
        exit_charge_estimate_units: economics.exit_charge_estimate.units(),
        net_pnl_units: economics.net_pnl.units(),
        realisable_net_units: economics.realisable_net.units(),
    }
}

pub(crate) fn dispatch_order(legs: &[LegIntent; BOX_LEGS], buy_first: bool) -> [usize; BOX_LEGS] {
    let mut order = [0, 1, 2, 3];
    if buy_first {
        order.sort_by_key(|at| match legs[*at].side {
            crate::strategy::depth::Side::Buy => 0,
            crate::strategy::depth::Side::Sell => 1,
        });
    }
    order
}

#[cfg(test)]
#[path = "../../tests/execution/plan.rs"]
mod tests;
