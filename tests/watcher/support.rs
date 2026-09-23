use std::sync::Arc;

use crate::dhan_api::feed_packets::{Depth, DepthLevel, DepthSide};
use crate::dhan_api::instruments::master::OptionType;
use crate::dhan_api::instruments::segments::ExchangeSegment;
use crate::market_data::contract::ContractTerms;
use crate::market_data::snapshot::{
    CaptureStats, ContractQuote, EvaluationSnapshot, StrikeSlot, UnderlyingQuote,
};
use crate::strategy::box_math::{EntryBudgets, ExitPolicy, FloorBasis};
use crate::strategy::fees::DHAN_NSE_OPTIONS;
use crate::strategy::money::{Money, Rate};
use crate::strategy::selector::{ScanBand, Selector};
use crate::watcher::config::WatcherConfig;

pub(crate) const STEP: i64 = 100 * 100_000;
pub(crate) const LOT: u32 = 50;

pub(crate) fn terms() -> ContractTerms {
    ContractTerms {
        lot_size: LOT,
        tick_size_units: 5_000,
        freeze_quantity: 90_000,
    }
}

pub(crate) fn ladder_depth(bid_rupees: i64, ask_rupees: i64, per_level: u32) -> Depth {
    let mut depth = Depth::default();
    for (level, entry) in depth.iter_mut().enumerate() {
        let step = i64::try_from(level).expect("five levels fit");
        *entry = DepthLevel {
            bid: DepthSide {
                price_units: Some((bid_rupees - step) * 100_000),
                quantity: per_level,
                orders: 1,
            },
            ask: DepthSide {
                price_units: Some((ask_rupees + step) * 100_000),
                quantity: per_level,
                orders: 1,
            },
        };
    }
    depth
}

pub(crate) fn thin_depth(bid_rupees: i64, ask_rupees: i64) -> Depth {
    let mut depth = Depth::default();
    depth[0] = DepthLevel {
        bid: DepthSide {
            price_units: Some(bid_rupees * 100_000),
            quantity: 1,
            orders: 1,
        },
        ask: DepthSide {
            price_units: Some(ask_rupees * 100_000),
            quantity: 1,
            orders: 1,
        },
    };
    depth
}

pub(crate) fn quote(
    strike_units: i64,
    option_type: OptionType,
    depth: Depth,
    security_id: i32,
) -> ContractQuote {
    ContractQuote {
        segment: ExchangeSegment::NseFno,
        security_id,
        option_type,
        strike_units,
        terms: terms(),
        depth,
        book_revision: 1,
        book_live: true,
        observed_us: Some(1),
    }
}

pub(crate) struct Ladder {
    pub(crate) call_bid: i64,
    pub(crate) call_ask: i64,
    pub(crate) put_bid: i64,
    pub(crate) put_ask: i64,
}

pub(crate) fn snapshot_with(
    strikes: usize,
    per_level: u32,
    prices: &dyn Fn(usize) -> Ladder,
) -> EvaluationSnapshot {
    let mut contracts = Vec::new();
    let mut slots = Vec::new();
    for at in 0..strikes {
        let strike_units = (at as i64 + 1) * STEP;
        let ladder = prices(at);
        let call = contracts.len();
        let id = i32::try_from(call).expect("fixture ids are small");
        contracts.push(quote(
            strike_units,
            OptionType::Call,
            if per_level == 0 {
                thin_depth(ladder.call_bid, ladder.call_ask)
            } else {
                ladder_depth(ladder.call_bid, ladder.call_ask, per_level)
            },
            id,
        ));
        contracts.push(quote(
            strike_units,
            OptionType::Put,
            if per_level == 0 {
                thin_depth(ladder.put_bid, ladder.put_ask)
            } else {
                ladder_depth(ladder.put_bid, ladder.put_ask, per_level)
            },
            id + 1,
        ));
        slots.push(StrikeSlot {
            strike_units,
            call,
            put: call + 1,
        });
    }

    let centre = (strikes as i64 / 2 + 1) * STEP;
    EvaluationSnapshot {
        sequence: 1,
        generation: 1,
        universe_version: 1,
        captured_us: 1_000,
        newest_update_us: Some(900),
        underlyings: vec![UnderlyingQuote {
            symbol: Arc::from("NIFTY"),
            expiry: Arc::from("2026-09-29"),
            lot_size: LOT,
            strike_step_units: STEP,
            subscribed_atm_units: Some(centre),
            spot_units: Some(centre),
            spot_live: true,
            strikes: slots,
        }],
        contracts,
        stats: CaptureStats::default(),
    }
}

pub(crate) fn box_ladder(at: usize) -> Ladder {
    let step = i64::try_from(at).expect("small") * 50;
    Ladder {
        call_bid: 500 - step,
        call_ask: 501 - step,
        put_bid: 100 + step,
        put_ask: 101 + step,
    }
}

pub(crate) fn config(band: ScanBand, quantity_aware: bool, gate_rupees: i64) -> WatcherConfig {
    WatcherConfig {
        band,
        heartbeat: std::time::Duration::from_millis(50),
        lot_multiplier: 1,
        budgets: EntryBudgets {
            entry_gate: Money::from_rupees(gate_rupees),
            entry_slippage: Money::from_rupees(250),
            exit_slippage: Money::from_rupees(250),
            safety_buffer: Money::from_rupees(150),
        },
        card: DHAN_NSE_OPTIONS,
        exit: ExitPolicy {
            convergence_floor: Money::from_rupees(200),
            convergence_fraction: Rate::new(20, 100),
            profit_capture_fraction: Rate::new(75, 100),
            minimum_capture_fraction: Rate::new(75, 100),
            minimum_exit_net: Money::from_rupees(600),
            exit_slippage: Money::from_rupees(250),
            floor_basis: FloorBasis::RealisableNet,
        },
        long_enabled: true,
        short_enabled: true,
        quantity_aware,
    }
}

pub(crate) fn planned(snapshot: &EvaluationSnapshot, band: ScanBand) -> Selector {
    let mut selector = Selector::new(Some(band));
    selector.reconcile(snapshot);
    selector
}
