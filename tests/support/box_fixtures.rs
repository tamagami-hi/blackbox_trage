use crate::box_arbitrage::strategy::box_math::{
    BOX_LEGS, Direction, EntryBudgets, ExitPolicy, LegQuote, OpenBox,
};
use crate::common::money::{Money, Quantity};
use crate::dhan::feed_packets::{DEPTH_LEVELS, Depth, DepthLevel, DepthSide};
use crate::market_data::ContractTerms;

pub(crate) const LOT_SIZE: u32 = 100;
pub(crate) const TICK_UNITS: i64 = 5_000;
pub(crate) const FREEZE_QUANTITY: u32 = 90_000;

pub(crate) fn price_units(rupees: i64) -> i64 {
    rupees * 100_000
}

pub(crate) fn terms() -> ContractTerms {
    ContractTerms {
        lot_size: LOT_SIZE,
        tick_size_units: TICK_UNITS,
        freeze_quantity: FREEZE_QUANTITY,
    }
}

pub(crate) fn quantity(units: u32) -> Quantity {
    Quantity::from_units(units).expect("a fixture quantity is positive")
}

pub(crate) fn side(price_units: i64, quantity: u32) -> DepthSide {
    DepthSide {
        price_units: Some(price_units),
        quantity,
        orders: 1,
    }
}

pub(crate) fn absent() -> DepthSide {
    DepthSide {
        price_units: None,
        quantity: 0,
        orders: 0,
    }
}

pub(crate) fn book(bids: [DepthSide; DEPTH_LEVELS], asks: [DepthSide; DEPTH_LEVELS]) -> Depth {
    let mut depth = Depth::default();
    for (level, entry) in depth.iter_mut().enumerate() {
        *entry = DepthLevel {
            bid: bids[level],
            ask: asks[level],
        };
    }
    depth
}

pub(crate) fn flat_book(bid_rupees: i64, ask_rupees: i64, quantity: u32) -> Depth {
    let mut depth = Depth::default();
    for (level, entry) in depth.iter_mut().enumerate() {
        let step = i64::try_from(level).expect("five levels fit an i64");
        *entry = DepthLevel {
            bid: side(price_units(bid_rupees - step), quantity),
            ask: side(price_units(ask_rupees + step), quantity),
        };
    }
    depth
}

pub(crate) fn two_level_leg(bids: [i64; 2], asks: [i64; 2], quantities: [u32; 2]) -> LegQuote {
    let mut depth = Depth::default();
    for (level, entry) in depth.iter_mut().take(2).enumerate() {
        *entry = DepthLevel {
            bid: side(price_units(bids[level]), quantities[level]),
            ask: side(price_units(asks[level]), quantities[level]),
        };
    }
    LegQuote {
        depth,
        terms: terms(),
    }
}

pub(crate) fn priced_legs() -> [LegQuote; BOX_LEGS] {
    [
        two_level_leg([349, 348], [350, 351], [60, 40]),
        two_level_leg([100, 99], [101, 102], [60, 40]),
        two_level_leg([329, 328], [330, 331], [60, 40]),
        two_level_leg([104, 103], [105, 106], [60, 40]),
    ]
}

pub(crate) fn reference_budgets() -> EntryBudgets {
    EntryBudgets {
        entry_slippage: Money::from_rupees(250),
        exit_slippage: Money::from_rupees(250),
        safety_buffer: Money::from_rupees(150),
        entry_gate: Money::from_rupees(1_200),
    }
}

pub(crate) fn reference_exit_policy() -> ExitPolicy {
    crate::box_arbitrage::strategy::report::reference_exit_policy()
}

pub(crate) fn reference_position() -> OpenBox {
    OpenBox {
        direction: Direction::Long,
        width_units: price_units(2_000),
        quantity: quantity(1),
        filled_debit: Money::ZERO,
        gross_edge_at_entry: Money::from_rupees(2_000),
        expected_net_at_entry: Money::from_rupees(1_200),
        entry_charges_incurred: Money::from_rupees(300),
    }
}

pub(crate) fn exit_basis() -> crate::box_arbitrage::execution::orders::ExitBasis {
    crate::box_arbitrage::execution::orders::ExitBasis {
        position: reference_position(),
        policy: reference_exit_policy(),
        forced: crate::box_arbitrage::strategy::box_math::Forced::No,
        terms: [terms(); BOX_LEGS],
        generation: 1,
        book_revisions: [0; BOX_LEGS],
    }
}
