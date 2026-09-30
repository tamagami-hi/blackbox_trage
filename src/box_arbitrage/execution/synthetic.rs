use super::orders::BoxIdentity;
use crate::box_arbitrage::strategy::box_math::{
    BOX_LEGS, EntryBudgets, ExitPolicy, FloorBasis, LegQuote,
};
use crate::common::money::{Money, Rate};
use crate::control::profiles::{ExecutionSettings, OrderType, ProductKind, Validity};
use crate::dhan::feed_packets::{Depth, DepthLevel, DepthSide};
use crate::market_data::ContractTerms;

pub(super) const LOWER_STRIKE: i64 = 24_000;
pub(super) const UPPER_STRIKE: i64 = 24_500;
pub(super) const DAY: &str = "0000-00-00";
pub(super) const MARGIN_RUPEES: i64 = 45_000;

const LOT_SIZE: u32 = 100;
const TICK_UNITS: i64 = 5_000;
const FREEZE_QUANTITY: u32 = 90_000;
const SECURITY_IDS: [i32; BOX_LEGS] = [70_001, 70_002, 70_003, 70_004];

pub(super) fn identity() -> BoxIdentity {
    BoxIdentity {
        box_key: format!(
            "WALKTHROUGH|2026-10-29|{}|{}|long",
            units(LOWER_STRIKE),
            units(UPPER_STRIKE)
        ),
        symbol: "WALKTHROUGH".to_owned(),
        expiry: "2026-10-29".to_owned(),
        lower_strike_units: units(LOWER_STRIKE),
        upper_strike_units: units(UPPER_STRIKE),
        security_ids: SECURITY_IDS,
        stock_option: false,
    }
}

pub(super) fn budgets() -> EntryBudgets {
    EntryBudgets {
        entry_slippage: Money::from_rupees(250),
        exit_slippage: Money::from_rupees(250),
        safety_buffer: Money::from_rupees(150),
        entry_gate: Money::from_rupees(1_200),
    }
}

pub(crate) fn exit_policy() -> ExitPolicy {
    ExitPolicy {
        convergence_floor: Money::from_rupees(500),
        convergence_fraction: Rate::new(25, 100),
        profit_capture_fraction: Rate::new(60, 100),
        minimum_capture_fraction: Rate::new(30, 100),
        minimum_exit_net: Money::from_rupees(100),
        exit_slippage: Money::from_rupees(250),
        floor_basis: FloorBasis::RealisableNet,
        depth_cover: None,
        twenty_level_walk: false,
    }
}

pub(super) fn execution() -> ExecutionSettings {
    ExecutionSettings {
        box_versus_broker_delta: false,
        lot_multiplier: 1,
        carry_overnight: false,
        close_by_ist_minute: 15 * 60 + 15,
        entries_stop_ist_minute: None,
        confirmation_poll_percent: Some(80),
        rewind_percent: Some(10),
        order_stream_tail_ms: Some(30_000),
        retry_percent: Some(90),
        retry_attempts: Some(0),
        buy_first_dispatch: true,
        leg_gap_ms: 0,
        order_type: OrderType::Limit,
        aggressive_limit_ticks: 0,
        validity: Validity::Day,
        product: ProductKind::Margin,
        quote_before_orders: true,
    }
}

pub(crate) fn entry_book() -> [LegQuote; BOX_LEGS] {
    [
        leg([349, 348], [350, 351], [60, 40]),
        leg([100, 99], [101, 102], [60, 40]),
        leg([329, 328], [330, 331], [60, 40]),
        leg([104, 103], [105, 106], [60, 40]),
    ]
}

pub(crate) fn closing_book() -> [LegQuote; BOX_LEGS] {
    [
        leg([353, 352], [354, 355], [60, 40]),
        leg([98, 97], [99, 100], [60, 40]),
        leg([353, 352], [354, 355], [60, 40]),
        leg([106, 105], [107, 108], [60, 40]),
    ]
}

pub(super) fn thin_book() -> [LegQuote; BOX_LEGS] {
    [
        leg([349, 348], [350, 351], [60, 40]),
        leg([100, 99], [101, 102], [30, 0]),
        leg([329, 328], [330, 331], [60, 40]),
        leg([104, 103], [105, 106], [60, 40]),
    ]
}

fn leg(bids: [i64; 2], asks: [i64; 2], quantities: [u32; 2]) -> LegQuote {
    let mut depth = Depth::default();
    for (level, entry) in depth.iter_mut().take(2).enumerate() {
        *entry = DepthLevel {
            bid: DepthSide {
                price_units: Some(units(bids[level])),
                quantity: quantities[level],
                orders: 1,
            },
            ask: DepthSide {
                price_units: Some(units(asks[level])),
                quantity: quantities[level],
                orders: 1,
            },
        };
    }
    LegQuote {
        depth,
        terms: terms(),
    }
}

fn terms() -> ContractTerms {
    ContractTerms {
        lot_size: LOT_SIZE,
        tick_size_units: TICK_UNITS,
        freeze_quantity: FREEZE_QUANTITY,
    }
}

pub(super) const fn units(rupees: i64) -> i64 {
    rupees * 100_000
}

pub(super) fn format_units(value: i64) -> String {
    crate::common::money::format_units(i128::from(value))
}
