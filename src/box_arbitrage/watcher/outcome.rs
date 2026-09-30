use std::sync::Arc;

use super::monitor::{BoxMark, ExitSignal};
use super::pending::Settling;
use crate::box_arbitrage::execution::orders::Pricing;
use crate::box_arbitrage::margin::admission::Blocked;
use crate::box_arbitrage::strategy::box_math::{BOX_LEGS, Direction, EntryBudgets};
use crate::common::depth::SideSummary;
use crate::common::fees::RateCardVersion;
use crate::common::money::{Money, Quantity};
use crate::market_data::snapshot::UnderlyingQuote;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct ArmCounts {
    pub(crate) evaluated: usize,
    pub(crate) unpriced: usize,
    pub(crate) qualified: usize,
    pub(crate) best_net_units: Option<i128>,
    pub(crate) thinned: usize,
}

impl ArmCounts {
    pub(super) fn consider(&mut self, net: Option<Money>, gate: Money) {
        let Some(net) = net else {
            self.unpriced += 1;
            return;
        };
        self.evaluated += 1;
        if net >= gate {
            self.qualified += 1;
        }
        self.best_net_units = Some(
            self.best_net_units
                .map_or(net.units(), |best| best.max(net.units())),
        );
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct PairEconomics {
    pub(crate) debit: Money,
    pub(crate) gross_edge: Money,
    pub(crate) entry_charges: Money,
    pub(crate) exit_charge_estimate: Money,
    pub(crate) expected_net: Money,
}

#[derive(Clone, Debug)]
pub(crate) struct Candidate {
    pub(crate) margin_required: Money,
    pub(crate) headroom: Option<Money>,
    pub(crate) symbol: Arc<str>,
    pub(crate) expiry: Arc<str>,
    pub(crate) direction: Direction,
    pub(crate) lower_strike_units: i64,
    pub(crate) upper_strike_units: i64,
    pub(crate) quantity: Quantity,
    pub(crate) budgets: EntryBudgets,
    pub(crate) economics: PairEconomics,
    pub(crate) legs: [SideSummary; BOX_LEGS],
    pub(crate) contract_ids: [i32; BOX_LEGS],
    pub(crate) legs_at: [usize; BOX_LEGS],
    pub(crate) tick_size_units: i64,
    pub(crate) stock_option: bool,
    pub(crate) rate_card_version: RateCardVersion,
    pub(crate) pricing: Pricing,
    pub(crate) twenty_decided: bool,
}

impl Candidate {
    pub(crate) fn box_id(&self) -> String {
        box_key(
            &self.symbol,
            &self.expiry,
            self.lower_strike_units,
            self.upper_strike_units,
            self.direction,
        )
    }
}

pub(crate) fn box_key(
    symbol: &str,
    expiry: &str,
    lower_strike_units: i64,
    upper_strike_units: i64,
    direction: Direction,
) -> String {
    format!(
        "{symbol}|{expiry}|{lower_strike_units}|{upper_strike_units}|{}",
        direction.label()
    )
}

pub(crate) const MAX_MISSED_PER_PASS: usize = 16;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct MissedBox {
    pub(crate) box_id: String,
    pub(crate) touch_net: Money,
    pub(crate) depth_net: Option<Money>,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct AdmissionCounts {
    pub(crate) admitted: usize,
    pub(crate) margin_unknown: usize,
    pub(crate) margin_pending: usize,
    pub(crate) insufficient_headroom: usize,
    pub(crate) exact_above_headroom: usize,
    pub(crate) no_authoritative_budget: usize,
    pub(crate) entries_stopped: bool,
}

impl AdmissionCounts {
    pub(super) fn record(&mut self, blocked: Blocked) {
        match blocked {
            Blocked::MarginUnknown => self.margin_unknown += 1,
            Blocked::MarginPending => self.margin_pending += 1,
            Blocked::InsufficientHeadroom => self.insufficient_headroom += 1,
            Blocked::ExactAboveHeadroom => self.exact_above_headroom += 1,
            Blocked::NoAuthoritativeBudget => self.no_authoritative_budget += 1,
        }
        if blocked.stops_all_entries() {
            self.entries_stopped = true;
        }
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Evaluation {
    pub(crate) snapshot_sequence: u64,
    pub(crate) generation: u32,
    pub(crate) touch: ArmCounts,
    pub(crate) depth: ArmCounts,
    pub(crate) proposals: Vec<Candidate>,
    pub(crate) admission: AdmissionCounts,
    pub(crate) duplication: DuplicationCounts,
    pub(crate) reserved_this_pass: Money,
    pub(crate) exits: Vec<ExitSignal>,
    pub(crate) marks: Vec<BoxMark>,
    pub(crate) settling: Vec<Settling>,
    pub(crate) missed: Vec<MissedBox>,
    pub(crate) detected: Vec<Detection>,
    pub(crate) deep: DeepCounts,
    pub(crate) watch: Vec<WatchBox>,
    pub(crate) signalled_us: Vec<u64>,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct DuplicationCounts {
    pub(crate) already_live: usize,
    pub(crate) in_flight: usize,
    pub(crate) underlying_held: usize,
    pub(crate) pair_taken: usize,
    pub(crate) refuted: usize,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct DeepCounts {
    pub(crate) passed: usize,
    pub(crate) waiting: usize,
    pub(crate) short: usize,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) enum WatchRank {
    Qualifying,
    Near { nearness_bp: i64 },
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct WatchAsk {
    pub(crate) direction: Direction,
    pub(crate) width_units: i64,
    pub(crate) quantity: Quantity,
    pub(crate) budgets: EntryBudgets,
    pub(crate) legs_at: [usize; BOX_LEGS],
    pub(crate) pricing: Pricing,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct WatchBox {
    pub(crate) contract_ids: [i32; BOX_LEGS],
    pub(crate) rank: WatchRank,
    pub(crate) ask: WatchAsk,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Qualifying {
    Proposed,
    InFlight,
    UnderlyingHeld,
    AlreadyLive,
    ShortOfHeadroom,
    Refuted,
    EntriesStopped,
    AwaitingDepth,
    ShortAtDepth,
    Near,
}

impl Qualifying {
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Proposed => "proposed",
            Self::InFlight => "in flight",
            Self::UnderlyingHeld => "underlying held",
            Self::AlreadyLive => "already live",
            Self::ShortOfHeadroom => "short of headroom",
            Self::Refuted => "refuted",
            Self::EntriesStopped => "entries stopped",
            Self::AwaitingDepth => "awaiting depth",
            Self::ShortAtDepth => "short at 20 levels",
            Self::Near => "near",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Detection {
    pub(crate) symbol: Arc<str>,
    pub(crate) expiry: Arc<str>,
    pub(crate) qualified: usize,
    pub(crate) best_net: Money,
    pub(crate) gross_edge: Money,
    pub(crate) margin_required: Money,
    pub(crate) quantity: Quantity,
    pub(crate) lower_strike_units: i64,
    pub(crate) upper_strike_units: i64,
    pub(crate) direction: Direction,
    pub(crate) entry_gate: Money,
    pub(crate) status: Qualifying,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Sighting<'quote> {
    pub(crate) underlying: &'quote UnderlyingQuote,
    pub(crate) lower_strike_units: i64,
    pub(crate) upper_strike_units: i64,
    pub(crate) direction: Direction,
    pub(crate) quantity: Quantity,
    pub(crate) entry_gate: Money,
}

impl Detection {
    pub(crate) fn of(
        seen: &Sighting<'_>,
        economics: &PairEconomics,
        margin_required: Money,
        status: Qualifying,
    ) -> Self {
        Self {
            symbol: Arc::clone(&seen.underlying.symbol),
            expiry: Arc::clone(&seen.underlying.expiry),
            qualified: 0,
            best_net: economics.expected_net,
            gross_edge: economics.gross_edge,
            margin_required,
            quantity: seen.quantity,
            lower_strike_units: seen.lower_strike_units,
            upper_strike_units: seen.upper_strike_units,
            direction: seen.direction,
            entry_gate: seen.entry_gate,
            status,
        }
    }
}
