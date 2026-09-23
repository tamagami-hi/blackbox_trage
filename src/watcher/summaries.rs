use crate::market_data::snapshot::{EvaluationSnapshot, StrikeSlot};
use crate::strategy::box_math::BOX_LEGS;
use crate::strategy::depth::{Side, SideSummary, touch, walk};
use crate::strategy::fees::{LegCharges, RateCard};
use crate::strategy::money::{Money, Quantity};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Arm {
    TouchOnly,
    DepthAware,
}

impl Arm {
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::TouchOnly => "touch_only",
            Self::DepthAware => "depth_aware",
        }
    }
}

pub(crate) const CALL_BUY: usize = 0;
pub(crate) const CALL_SELL: usize = 1;
pub(crate) const PUT_BUY: usize = 2;
pub(crate) const PUT_SELL: usize = 3;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Bundle {
    pub(crate) a_debit: Money,
    pub(crate) b_debit: Money,
    pub(crate) a_entry_charges: Money,
    pub(crate) b_entry_charges: Money,
    pub(crate) a_exit_charges: Money,
    pub(crate) b_exit_charges: Money,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct StrikeSummary {
    pub(crate) strike_units: i64,
    pub(crate) call: usize,
    pub(crate) put: usize,
    pub(crate) bundle: Option<Bundle>,
    pub(crate) sides: Option<[SideSummary; BOX_LEGS]>,
}

impl StrikeSummary {
    pub(crate) fn unavailable(slot: StrikeSlot) -> Self {
        Self {
            strike_units: slot.strike_units,
            call: slot.call,
            put: slot.put,
            bundle: None,
            sides: None,
        }
    }
}

pub(crate) fn summarise(
    snapshot: &EvaluationSnapshot,
    slot: StrikeSlot,
    arm: Arm,
    quantity: Quantity,
    card: &RateCard,
) -> StrikeSummary {
    let Some(call) = snapshot.contract(slot.call) else {
        return StrikeSummary::unavailable(slot);
    };
    let Some(put) = snapshot.contract(slot.put) else {
        return StrikeSummary::unavailable(slot);
    };
    if !call.book_live || !put.book_live {
        return StrikeSummary::unavailable(slot);
    }

    let price = |depth: &_, side: Side| match arm {
        Arm::TouchOnly => touch(depth, side, quantity),
        Arm::DepthAware => walk(depth, side, quantity),
    };

    let Some(call_buy) = price(&call.depth, Side::Buy) else {
        return StrikeSummary::unavailable(slot);
    };
    let Some(call_sell) = price(&call.depth, Side::Sell) else {
        return StrikeSummary::unavailable(slot);
    };
    let Some(put_buy) = price(&put.depth, Side::Buy) else {
        return StrikeSummary::unavailable(slot);
    };
    let Some(put_sell) = price(&put.depth, Side::Sell) else {
        return StrikeSummary::unavailable(slot);
    };

    let sides = [call_buy, call_sell, put_buy, put_sell];
    match fold(&sides, card) {
        Some(bundle) => StrikeSummary {
            strike_units: slot.strike_units,
            call: slot.call,
            put: slot.put,
            bundle: Some(bundle),
            sides: Some(sides),
        },
        None => StrikeSummary::unavailable(slot),
    }
}

fn fold(sides: &[SideSummary; BOX_LEGS], card: &RateCard) -> Option<Bundle> {
    let charge = |at: usize, side: Side| {
        LegCharges::of(card, side, sides[at].turnover).map(|charges| charges.total)
    };

    Some(Bundle {
        a_debit: sides[CALL_BUY].turnover.sub(sides[PUT_SELL].turnover)?,
        b_debit: sides[PUT_BUY].turnover.sub(sides[CALL_SELL].turnover)?,
        a_entry_charges: charge(CALL_BUY, Side::Buy)?.add(charge(PUT_SELL, Side::Sell)?)?,
        b_entry_charges: charge(PUT_BUY, Side::Buy)?.add(charge(CALL_SELL, Side::Sell)?)?,
        a_exit_charges: charge(CALL_BUY, Side::Sell)?.add(charge(PUT_SELL, Side::Buy)?)?,
        b_exit_charges: charge(PUT_BUY, Side::Sell)?.add(charge(CALL_SELL, Side::Buy)?)?,
    })
}

#[cfg(test)]
#[path = "../../tests/watcher/summaries.rs"]
mod tests;
