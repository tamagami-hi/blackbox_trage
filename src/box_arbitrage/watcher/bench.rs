use std::sync::Arc;
use std::time::Instant;

use anyhow::{Result, bail};

use super::config::WatcherConfig;
use super::evaluator::{AdmissionState, Scratch, evaluate};
use super::watchlist::MAX_WATCHED_BOXES;
use crate::box_arbitrage::margin::admission::MarginRead;
use crate::box_arbitrage::margin::admission::Reservations;
use crate::box_arbitrage::margin::budget::{Ledger, effective};
use crate::box_arbitrage::margin::table::{Entry, MarginTable, key_space};
use crate::box_arbitrage::strategy::box_math::{EntryBudgets, ExitPolicy, FloorBasis};
use crate::box_arbitrage::strategy::selector::{ScanBand, Selector};
use crate::common::fees::DHAN_NSE_OPTIONS;
use crate::common::money::{Money, Rate, format_rupees};
use crate::control::profiles::{MarginSettings, MarginSource};
use crate::dhan::feed_packets::{Depth, DepthLevel, DepthSide};
use crate::dhan::instruments::master::OptionType;
use crate::dhan::instruments::segments::ExchangeSegment;
use crate::market::clock::elapsed_us;
use crate::market_data::contract::ContractTerms;
use crate::market_data::snapshot::{
    CaptureStats, ContractQuote, EvaluationSnapshot, StrikeSlot, UnderlyingQuote,
};
use crate::market_data::spots::{SpotKey, Spots};
use crate::metrics::latency::Ring;

const UNDERLYINGS: usize = 215;
const SUBSCRIBED_STRIKES: usize = 11;
const LOT_SIZE: u32 = 50;
const LEVEL_QUANTITY: u32 = 40;
const STRIKE_STEP_UNITS: i64 = 100 * 100_000;
const PASSES: usize = 200;
const BENCH_MARGIN_PER_LOT: Money = Money::from_rupees(40_000);
const BENCH_BUDGET_PAISE: i64 = 100_000_000_000;

pub(crate) fn run() -> Result<()> {
    let (snapshot, spots) = synthetic_universe();
    let config = bench_config();
    let mut selector = Selector::new(Some(ScanBand::Three));
    if !selector.reconcile(&snapshot, &spots) {
        bail!("the synthetic universe produced no scan plan");
    }
    let Some(plan) = selector.plan() else {
        bail!("the synthetic universe produced no scan plan");
    };
    let summary = selector.summary();

    println!(
        "synthetic universe: {} underlyings, {} contracts, band {}, {} eligible, {} pairs",
        snapshot.underlyings.len(),
        snapshot.contracts.len(),
        summary.band,
        summary.stats.eligible_underlyings,
        summary.stats.pairs
    );
    println!(
        "profile: {} lots of {}, both directions, gate {}, rate card {}",
        config.lot_multiplier,
        LOT_SIZE,
        format_rupees(config.budgets.entry_gate),
        config.card.version
    );

    let mut scratch = Scratch::default();
    let nothing_live = crate::box_arbitrage::execution::orders::Exposure::default();
    let margin = key_space(&snapshot, plan, &config.directions(), config.product)
        .into_iter()
        .fold(MarginTable::default(), |table, (key, _)| {
            table.recorded(
                key,
                Entry::Measured {
                    per_lot: BENCH_MARGIN_PER_LOT,
                    observed_at_ms: 0,
                },
            )
        });
    let reservations = Reservations::default();
    let in_flight = crate::box_arbitrage::execution::line::InFlight::default();
    let budget = effective(&bench_margin_settings(), Ledger::default(), None);
    let mut ring = Ring::default();
    let mut last = None;

    for _ in 0..PASSES {
        let since = Instant::now();
        let mut admission = AdmissionState {
            margin: MarginRead {
                table: &margin,
                now_ms: 0,
                stale_ms: None,
                lots: config.lot_multiplier,
                pad_percent: bench_margin_settings().pad_percent,
                held: &[],
                hold_ms: None,
            },
            committed: &reservations,
            budget: &budget,
            in_flight: &in_flight,
            now_ms: 0,
            watched_boxes: MAX_WATCHED_BOXES,
        };
        let outcome = evaluate(
            &snapshot,
            plan,
            &config,
            &mut scratch,
            &mut admission,
            &nothing_live,
        );
        ring.record(elapsed_us(since));
        last = Some(outcome);
    }

    let Some(outcome) = last else {
        bail!("no pass completed");
    };

    println!(
        "scan over {PASSES} passes: p50 {}us p95 {}us p99 {}us max {}us",
        percentile(&ring, 50),
        percentile(&ring, 95),
        percentile(&ring, 99),
        ring.largest().unwrap_or(0)
    );
    println!(
        "touch arm: {} evaluated, {} unpriced, {} qualified",
        outcome.touch.evaluated, outcome.touch.unpriced, outcome.touch.qualified
    );
    println!(
        "depth arm: {} evaluated, {} unpriced, {} qualified",
        outcome.depth.evaluated, outcome.depth.unpriced, outcome.depth.qualified
    );
    println!("proposals emitted: {}", outcome.proposals.len());
    println!(
        "this machine is not the deployment target; re-run on the VPS before treating any figure \
         here as the p99 that matters"
    );
    Ok(())
}

fn percentile(ring: &Ring, at: u32) -> u64 {
    ring.percentile(at).unwrap_or(0)
}

fn bench_config() -> WatcherConfig {
    WatcherConfig {
        band: ScanBand::Three,
        heartbeat: std::time::Duration::from_millis(50),
        lot_multiplier: 1,
        budgets: EntryBudgets {
            entry_gate: Money::from_rupees(1_200),
            entry_slippage: Money::from_rupees(250),
            exit_slippage: Money::from_rupees(250),
            safety_buffer: Money::from_rupees(150),
        },
        per_unit: crate::box_arbitrage::strategy::thresholds::PerUnit::default(),
        card: DHAN_NSE_OPTIONS,
        exit: ExitPolicy {
            convergence_floor: Money::from_rupees(200),
            convergence_fraction: Rate::new(20, 100),
            profit_capture_fraction: Rate::new(75, 100),
            minimum_capture_fraction: Rate::new(75, 100),
            minimum_exit_net: Money::from_rupees(600),
            exit_slippage: Money::from_rupees(250),
            floor_basis: FloorBasis::RealisableNet,
            depth_cover: None,
            twenty_level_walk: false,
        },
        long_enabled: true,
        short_enabled: true,
        quantity_aware: true,
        duplication: crate::control::profiles::Duplication::HighestExpectedNet,
        product: crate::control::profiles::ProductKind::Margin,
        close_by_minute: crate::market::session::CLOSE_MINUTE - 10,
        entries_stop_minute: crate::market::session::CLOSE_MINUTE - 10,
        carry_overnight: false,
        expiry_safety_minutes: 0,
        minimum_hold_ms: 0,
        prequote_ms: None,
        depth_pad_percent: 0,
        shares: None,
        near: None,
        stage_two: crate::box_arbitrage::watcher::deep_stage::StageTwo::Off,
        depth_feed: true,
        quote_before_depth: false,
    }
}

fn bench_margin_settings() -> MarginSettings {
    MarginSettings {
        entered_budget_paise: BENCH_BUDGET_PAISE,
        authoritative_source: MarginSource::EnteredBudget,
        increase_with_realised_profit: false,
        decrease_with_realised_loss: false,
        refresh_seconds: 0,
        pad_percent: Some(100),
    }
}

fn terms() -> ContractTerms {
    ContractTerms {
        lot_size: LOT_SIZE,
        tick_size_units: 5_000,
        freeze_quantity: 90_000,
    }
}

fn five_level(bid_rupees: i64, ask_rupees: i64) -> Depth {
    let mut depth = Depth::default();
    for (level, entry) in depth.iter_mut().enumerate() {
        let step = i64::try_from(level).unwrap_or(0);
        *entry = DepthLevel {
            bid: DepthSide {
                price_units: Some((bid_rupees - step) * 100_000),
                quantity: LEVEL_QUANTITY,
                orders: 3,
            },
            ask: DepthSide {
                price_units: Some((ask_rupees + step) * 100_000),
                quantity: LEVEL_QUANTITY,
                orders: 3,
            },
        };
    }
    depth
}

fn synthetic_universe() -> (EvaluationSnapshot, Spots) {
    let mut contracts = Vec::with_capacity(UNDERLYINGS * SUBSCRIBED_STRIKES * 2);
    let mut underlyings = Vec::with_capacity(UNDERLYINGS);
    let mut prices = Vec::with_capacity(UNDERLYINGS);
    let expiry: Arc<str> = Arc::from("2026-09-29");

    for underlying in 0..UNDERLYINGS {
        let mut slots = Vec::with_capacity(SUBSCRIBED_STRIKES);
        for at in 0..SUBSCRIBED_STRIKES {
            let strike_units = (at as i64 + 1) * STRIKE_STEP_UNITS;
            let drift = i64::try_from(at).unwrap_or(0) * 50;
            let call = contracts.len();
            let id = i32::try_from(call).unwrap_or(i32::MAX);
            contracts.push(ContractQuote {
                segment: ExchangeSegment::NseFno,
                security_id: id,
                option_type: OptionType::Call,
                strike_units,
                terms: terms(),
                depth: five_level(600 - drift, 601 - drift),
                book_revision: 1,
                book_live: true,
                observed_us: Some(1),
            });
            contracts.push(ContractQuote {
                segment: ExchangeSegment::NseFno,
                security_id: id.saturating_add(1),
                option_type: OptionType::Put,
                strike_units,
                terms: terms(),
                depth: five_level(100 + drift, 101 + drift),
                book_revision: 1,
                book_live: true,
                observed_us: Some(1),
            });
            slots.push(StrikeSlot {
                strike_units,
                call,
                put: call + 1,
            });
        }
        let centre = (SUBSCRIBED_STRIKES as i64 / 2 + 1) * STRIKE_STEP_UNITS;
        let spot = SpotKey {
            segment: ExchangeSegment::IdxI,
            security_id: underlying as i32 + 1,
        };
        prices.push((spot, centre));
        underlyings.push(UnderlyingQuote {
            symbol: Arc::from(format!("SYN{underlying:03}").as_str()),
            expiry: Arc::clone(&expiry),
            lot_size: LOT_SIZE,
            strike_step_units: STRIKE_STEP_UNITS,
            spot,
            stock_option: false,
            strikes: slots,
        });
    }

    let snapshot = EvaluationSnapshot {
        sequence: 1,
        generation: 1,
        universe_version: 1,
        captured_us: 0,
        newest_update_us: Some(0),
        underlyings,
        contracts,
        deep: Vec::new(),
        stats: CaptureStats::default(),
    };
    (
        snapshot,
        Spots::from_prices(prices, tokio::time::Instant::now(), 0),
    )
}

#[cfg(test)]
#[path = "../../../tests/box_arbitrage/watcher/bench.rs"]
mod tests;
