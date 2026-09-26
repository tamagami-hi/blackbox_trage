use crate::box_arbitrage::strategy::box_math::BOX_LEGS;
use crate::common::depth::{Side, SideSummary, padded, touch, walk};
use crate::common::fees::{LegCharges, RateCard};
use crate::common::money::{Money, Quantity};
use crate::market_data::snapshot::{EvaluationSnapshot, StrikeSlot};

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
pub(crate) struct Half {
    pub(crate) debit: Money,
    pub(crate) entry_charges: Money,
    pub(crate) exit_charges: Money,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Bundle {
    pub(crate) a: Option<Half>,
    pub(crate) b: Option<Half>,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct StrikeSummary {
    pub(crate) strike_units: i64,
    pub(crate) call: usize,
    pub(crate) put: usize,
    pub(crate) bundle: Option<Bundle>,
    pub(crate) sides: [Option<SideSummary>; BOX_LEGS],
    pub(crate) thinned: bool,
}

impl StrikeSummary {
    pub(crate) fn unavailable(slot: StrikeSlot) -> Self {
        Self {
            strike_units: slot.strike_units,
            call: slot.call,
            put: slot.put,
            bundle: None,
            sides: [None; BOX_LEGS],
            thinned: false,
        }
    }
}

pub(crate) fn summarise(
    snapshot: &EvaluationSnapshot,
    slot: StrikeSlot,
    arm: Arm,
    quantity: Quantity,
    card: &RateCard,
    pad_percent: u32,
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
    let over_freeze = |freeze: u32| freeze > 0 && quantity.units() > freeze;
    if over_freeze(call.terms.freeze_quantity) || over_freeze(put.terms.freeze_quantity) {
        return StrikeSummary::unavailable(slot);
    }

    let (call_book, put_book) = (
        padded(&call.depth, pad_percent),
        padded(&put.depth, pad_percent),
    );
    let price = |depth: &_, side: Side| match arm {
        Arm::TouchOnly => touch(depth, side, quantity),
        Arm::DepthAware => walk(depth, side, quantity),
    };

    let sides = match arm {
        Arm::TouchOnly => [
            price(&call.depth, Side::Buy),
            price(&call.depth, Side::Sell),
            price(&put.depth, Side::Buy),
            price(&put.depth, Side::Sell),
        ],
        Arm::DepthAware => [
            price(&call_book, Side::Buy),
            price(&call_book, Side::Sell),
            price(&put_book, Side::Buy),
            price(&put_book, Side::Sell),
        ],
    };
    let thinned = arm == Arm::DepthAware
        && [
            (&call.depth, Side::Buy, sides[0].is_some()),
            (&call.depth, Side::Sell, sides[1].is_some()),
            (&put.depth, Side::Buy, sides[2].is_some()),
            (&put.depth, Side::Sell, sides[3].is_some()),
        ]
        .into_iter()
        .any(|(book, side, priced)| !priced && walk(book, side, quantity).is_some());
    let bundle = Bundle {
        a: half(&sides, CALL_BUY, PUT_SELL, card),
        b: half(&sides, PUT_BUY, CALL_SELL, card),
    };
    if bundle.a.is_none() && bundle.b.is_none() {
        return StrikeSummary {
            thinned,
            ..StrikeSummary::unavailable(slot)
        };
    }
    StrikeSummary {
        strike_units: slot.strike_units,
        call: slot.call,
        put: slot.put,
        bundle: Some(bundle),
        sides,
        thinned,
    }
}

fn half(
    sides: &[Option<SideSummary>; BOX_LEGS],
    bought: usize,
    sold: usize,
    card: &RateCard,
) -> Option<Half> {
    let buy = sides[bought]?.turnover;
    let sell = sides[sold]?.turnover;
    let charge = |side: Side, turnover: Money| {
        LegCharges::of(card, side, turnover).map(|charges| charges.total)
    };
    Some(Half {
        debit: buy.sub(sell)?,
        entry_charges: charge(Side::Buy, buy)?.add(charge(Side::Sell, sell)?)?,
        exit_charges: charge(Side::Sell, buy)?.add(charge(Side::Buy, sell)?)?,
    })
}

#[cfg(test)]
#[path = "../../../tests/box_arbitrage/watcher/summaries.rs"]
mod tests;
