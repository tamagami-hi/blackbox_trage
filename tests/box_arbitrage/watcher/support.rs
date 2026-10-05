use std::sync::Arc;

use crate::box_arbitrage::margin::admission::MarginRead;
use crate::box_arbitrage::margin::admission::Reservations;
use crate::box_arbitrage::margin::budget::{Budget, Ledger, effective};
use crate::box_arbitrage::margin::table::{BoxKey, Entry, MarginTable, key_space};
use crate::box_arbitrage::strategy::box_math::{EntryBudgets, ExitPolicy, FloorBasis};
use crate::box_arbitrage::strategy::selector::{ScanBand, ScanPlan, Selector};
use crate::box_arbitrage::watcher::config::WatcherConfig;
use crate::box_arbitrage::watcher::evaluator::AdmissionState;
use crate::common::fees::DHAN_NSE_OPTIONS;
use crate::common::money::{Money, Rate};
use crate::control::profiles::MarginSettings;
use crate::control::profiles::MarginSource;
use crate::dhan::feed_packets::{Depth, DepthLevel, DepthSide};
use crate::dhan::instruments::master::OptionType;
use crate::dhan::instruments::segments::ExchangeSegment;
use crate::market_data::contract::ContractTerms;
use crate::market_data::snapshot::{
    CaptureStats, ContractQuote, EvaluationSnapshot, StrikeSlot, UnderlyingQuote,
};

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
    snapshot_of(1, strikes, per_level, prices)
}

pub(crate) fn snapshot_of(
    underlyings: usize,
    strikes: usize,
    per_level: u32,
    prices: &dyn Fn(usize) -> Ladder,
) -> EvaluationSnapshot {
    let mut contracts = Vec::new();
    let mut books = Vec::new();

    for underlying in 0..underlyings {
        let mut slots = Vec::new();
        for at in 0..strikes {
            let strike_units = (at as i64 + 1) * STEP;
            let ladder = prices(at);
            let call = contracts.len();
            let id = i32::try_from(call).expect("fixture ids are small");
            let depth_of = |bid, ask| {
                if per_level == 0 {
                    thin_depth(bid, ask)
                } else {
                    ladder_depth(bid, ask, per_level)
                }
            };
            contracts.push(quote(
                strike_units,
                OptionType::Call,
                depth_of(ladder.call_bid, ladder.call_ask),
                id,
            ));
            contracts.push(quote(
                strike_units,
                OptionType::Put,
                depth_of(ladder.put_bid, ladder.put_ask),
                id + 1,
            ));
            slots.push(StrikeSlot {
                strike_units,
                call,
                put: call + 1,
            });
        }

        books.push(UnderlyingQuote {
            symbol: Arc::from(format!("SYN{underlying}").as_str()),
            expiry: Arc::from("2026-09-29"),
            lot_size: LOT,
            strike_step_units: STEP,
            spot: crate::market_data::spots::SpotKey {
                segment: crate::dhan::instruments::segments::ExchangeSegment::IdxI,
                security_id: i32::try_from(underlying).expect("fixture ids are small") + 1,
            },
            stock_option: false,
            strikes: slots,
        });
    }

    EvaluationSnapshot {
        sequence: 1,
        generation: 1,
        universe_version: 1,
        captured_us: 1_000,
        newest_update_us: Some(900),
        underlyings: books,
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
        },
        long_enabled: true,
        short_enabled: true,
        quantity_aware,
        duplication: crate::control::profiles::Duplication::HighestExpectedNet,
        product: crate::control::profiles::ProductKind::Margin,
        close_by_minute: 15 * 60 + 20,
        entries_stop_minute: 15 * 60 + 20,
        carry_overnight: false,
        expiry_safety_minutes: 0,
        minimum_hold_ms: 0,
        prequote_ms: None,
        depth_pad_percent: 0,
        shares: None,
        near_percent: None,
        stock_options_live: false,
    }
}

pub(crate) fn selected(
    selector: &Selector,
) -> tokio::sync::watch::Receiver<
    std::sync::Arc<crate::box_arbitrage::strategy::selection::Selection>,
> {
    let selection = crate::box_arbitrage::strategy::selection::Selection {
        plan: selector.shared_plan(),
    };
    tokio::sync::watch::channel(std::sync::Arc::new(selection)).1
}

pub(crate) fn centred_spots(snapshot: &EvaluationSnapshot) -> crate::market_data::spots::Spots {
    crate::market_data::spots::Spots::from_prices(
        snapshot.underlyings.iter().map(|underlying| {
            let centre = (underlying.strikes.len() as i64 / 2 + 1) * STEP;
            (underlying.spot, centre)
        }),
        tokio::time::Instant::now(),
        0,
    )
}

pub(crate) fn planned(snapshot: &EvaluationSnapshot, band: ScanBand) -> Selector {
    let mut selector = Selector::new(Some(band));
    selector.reconcile(snapshot, &centred_spots(snapshot));
    selector
}

pub(crate) struct Admission {
    pub(crate) margin: MarginTable,
    pub(crate) lots: u32,
    pub(crate) reservations: Reservations,
    pub(crate) budget: Budget,
    pub(crate) in_flight: crate::box_arbitrage::execution::line::InFlight,
    pub(crate) held: Vec<crate::box_arbitrage::execution::orders::MarginHeld>,
}

pub(crate) fn generous_budget() -> Budget {
    effective(
        &MarginSettings {
            entered_budget_paise: 10_000_000_000,
            authoritative_source: MarginSource::EnteredBudget,
            increase_with_realised_profit: false,
            decrease_with_realised_loss: false,
            refresh_seconds: 0,
            pad_percent: Some(100),
        },
        Ledger::default(),
        None,
    )
}

impl Admission {
    pub(crate) fn state(&mut self) -> AdmissionState<'_> {
        AdmissionState {
            now_ms: 0,
            margin: MarginRead {
                table: &self.margin,
                now_ms: 1,
                stale_ms: None,
                lots: self.lots,
                pad_percent: Some(100),
                held: &self.held,
                hold_ms: None,
            },
            committed: &self.reservations,
            budget: &self.budget,
            in_flight: &self.in_flight,
        }
    }
}

pub(crate) fn empty_admission() -> Admission {
    Admission {
        margin: MarginTable::default(),
        lots: 1,
        reservations: Reservations::default(),
        budget: generous_budget(),
        in_flight: crate::box_arbitrage::execution::line::InFlight::default(),
        held: Vec::new(),
    }
}

pub(crate) fn primed_admission(
    snapshot: &EvaluationSnapshot,
    plan: &ScanPlan,
    config: &WatcherConfig,
) -> Admission {
    primed_admission_at(snapshot, plan, config, 1, 100_000_000)
}

pub(crate) fn primed_admission_at(
    snapshot: &EvaluationSnapshot,
    plan: &ScanPlan,
    config: &WatcherConfig,
    required_rupees: i64,
    budget_rupees: i64,
) -> Admission {
    primed_admission_with(snapshot, plan, config, |_| required_rupees, budget_rupees)
}

pub(crate) fn primed_admission_with(
    snapshot: &EvaluationSnapshot,
    plan: &ScanPlan,
    config: &WatcherConfig,
    required_rupees: impl Fn(&BoxKey) -> i64,
    budget_rupees: i64,
) -> Admission {
    let margin = key_space(snapshot, plan, &config.directions(), config.product)
        .into_iter()
        .fold(MarginTable::default(), |table, (key, _)| {
            let per_lot = Money::from_rupees(required_rupees(&key));
            table.recorded(
                key,
                Entry::Measured {
                    per_lot,
                    observed_at_ms: 1,
                },
            )
        });
    Admission {
        margin,
        lots: config.lot_multiplier,
        reservations: Reservations::default(),
        budget: effective(
            &MarginSettings {
                entered_budget_paise: budget_rupees * 100,
                authoritative_source: MarginSource::EnteredBudget,
                increase_with_realised_profit: false,
                decrease_with_realised_loss: false,
                refresh_seconds: 0,
                pad_percent: Some(100),
            },
            Ledger::default(),
            None,
        ),
        in_flight: crate::box_arbitrage::execution::line::InFlight::default(),
        held: Vec::new(),
    }
}

pub(crate) fn nothing_live() -> crate::box_arbitrage::execution::orders::Exposure {
    crate::box_arbitrage::execution::orders::Exposure::default()
}

pub(crate) fn idle_dispatch() -> crate::box_arbitrage::watcher::dispatch::Dispatch {
    crate::box_arbitrage::watcher::dispatch::Dispatch {
        commands: crate::box_arbitrage::execution::line::detached(),
        execution: crate::control::fixtures::sane().execution,
        card: crate::common::fees::DHAN_NSE_OPTIONS,
        profile_revision: None,
    }
}

pub(crate) fn nothing_exposed()
-> tokio::sync::watch::Receiver<std::sync::Arc<crate::box_arbitrage::execution::orders::Exposure>> {
    let (sender, receiver) = tokio::sync::watch::channel(std::sync::Arc::new(nothing_live()));
    drop(sender);
    receiver
}

pub(crate) fn running() -> tokio::sync::watch::Receiver<crate::control::Authority> {
    stopped_or_running(true).1
}

pub(crate) fn stopped_or_running(
    running: bool,
) -> (
    tokio::sync::watch::Sender<crate::control::Authority>,
    tokio::sync::watch::Receiver<crate::control::Authority>,
) {
    tokio::sync::watch::channel(crate::control::Authority {
        killed: false,
        running,
        entries_open: running,
        live_permitted: false,
    })
}

pub(crate) fn generous_margin_settings() -> MarginSettings {
    MarginSettings {
        entered_budget_paise: 10_000_000_000,
        authoritative_source: MarginSource::EnteredBudget,
        increase_with_realised_profit: false,
        decrease_with_realised_loss: false,
        refresh_seconds: 0,
        pad_percent: Some(100),
    }
}

pub(crate) fn trading_midday() -> i64 {
    let mut day = crate::market::clock::ist_day_number(crate::market::clock::now_seconds());
    while crate::market::clock::is_weekend(day) {
        day += 1;
    }
    day * crate::market::clock::SECONDS_PER_DAY + 11 * 3_600
        - crate::market::clock::IST_OFFSET_SECONDS
}

pub(crate) fn quoting(
    watcher: crate::box_arbitrage::watcher::scheduler::Watcher,
    snapshot: &crate::market_data::snapshot::EvaluationSnapshot,
) -> crate::box_arbitrage::watcher::scheduler::Watcher {
    use crate::box_arbitrage::margin::poll::{QuotedLeg, QuotedLegs};
    let legs: QuotedLegs = snapshot
        .contracts
        .iter()
        .filter(|contract| contract.book_live)
        .map(|contract| {
            (
                contract.security_id,
                QuotedLeg {
                    depth: contract.depth,
                    at_ms: i64::MAX / 4,
                },
            )
        })
        .collect();
    let (_sender, quoted) = tokio::sync::watch::channel(std::sync::Arc::new(legs));
    watcher.with_quotes(
        quoted,
        std::sync::Arc::new(tokio::sync::watch::Sender::new(std::sync::Arc::new(
            Vec::new(),
        ))),
    )
}

pub(crate) fn quoted_legs(
    snapshot: &EvaluationSnapshot,
    at_ms: i64,
) -> crate::box_arbitrage::margin::poll::QuotedLegs {
    snapshot
        .contracts
        .iter()
        .map(|contract| {
            (
                contract.security_id,
                crate::box_arbitrage::margin::poll::QuotedLeg {
                    depth: contract.depth,
                    at_ms,
                },
            )
        })
        .collect()
}
