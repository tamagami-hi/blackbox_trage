use serde::{Deserialize, Serialize};

use crate::box_arbitrage::strategy::box_math::{BOX_LEGS, Direction, ExitReason, Role};
use crate::common::depth::Side;
use crate::control::profiles::{OrderType, ProductKind, Validity};

pub(crate) const JOURNAL_VERSION: u32 = 1;

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Mode {
    #[default]
    Paper,
    Live,
}

impl Mode {
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Paper => "paper",
            Self::Live => "live",
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum BoxPhase {
    Entry,
    Exit,
    Unwind,
}

impl BoxPhase {
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Entry => "entry",
            Self::Exit => "exit",
            Self::Unwind => "unwind",
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum MarginBasis {
    Estimated,
    Exact,
}

impl MarginBasis {
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Estimated => "estimated",
            Self::Exact => "exact",
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct LegIntent {
    pub(crate) role: Role,
    pub(crate) side: Side,
    pub(crate) security_id: i32,
    pub(crate) limit_units: i64,
    pub(crate) quantity_units: u32,
    pub(crate) reference_turnover_units: i128,
}

pub(crate) const QUOTED_LEVELS: usize = 5;

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct QuotedBook {
    pub(crate) resting: [[i64; 2]; QUOTED_LEVELS],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) last_price_units: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) last_trade_at_s: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) volume: Option<u64>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct SourcedLeg {
    pub(crate) feed_turnover_units: i128,
    pub(crate) quote_turnover_units: Option<i128>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) quoted: Option<QuotedBook>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct JournalledEstimate {
    pub(crate) units: i128,
    pub(crate) observed_at_ms: i64,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct EntrySources {
    pub(crate) feed_net_units: i128,
    pub(crate) quote_net_units: Option<i128>,
    pub(crate) legs: [SourcedLeg; BOX_LEGS],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) quoted_at_ms: Option<i64>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct EntryIntent {
    pub(crate) intent: String,
    pub(crate) box_key: String,
    pub(crate) mode: Mode,
    pub(crate) symbol: String,
    pub(crate) expiry: String,
    pub(crate) direction: Direction,
    pub(crate) lower_strike_units: i64,
    pub(crate) upper_strike_units: i64,
    pub(crate) width_units: i64,
    pub(crate) quantity_units: u32,
    pub(crate) legs: [LegIntent; BOX_LEGS],
    pub(crate) order_type: OrderType,
    pub(crate) validity: Validity,
    pub(crate) product: ProductKind,
    pub(crate) buy_first: bool,
    #[serde(default)]
    pub(crate) leg_gap_ms: u64,
    #[serde(default)]
    pub(crate) stock_option: bool,
    pub(crate) margin_units: i128,
    pub(crate) margin_basis: MarginBasis,
    #[serde(default)]
    pub(crate) cached_margin_units: Option<Box<i128>>,
    pub(crate) debit_units: i128,
    pub(crate) gross_edge_units: i128,
    pub(crate) entry_charges_units: i128,
    pub(crate) exit_charge_estimate_units: i128,
    pub(crate) expected_net_units: i128,
    pub(crate) rate_card_version: String,
    pub(crate) profile_revision: Option<u64>,
    #[serde(default)]
    pub(crate) sources: Option<Box<EntrySources>>,
    #[serde(default)]
    pub(crate) margin_estimate: Option<JournalledEstimate>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct ExitIntent {
    pub(crate) intent: String,
    pub(crate) attempt: u32,
    pub(crate) reason: ExitReason,
    #[serde(default = "exits_were_limits_before_this_field")]
    pub(crate) order_type: OrderType,
    pub(crate) legs: [LegIntent; BOX_LEGS],
    pub(crate) closing_credit_units: i128,
    pub(crate) exit_charge_estimate_units: i128,
    pub(crate) net_pnl_units: i128,
    pub(crate) realisable_net_units: i128,
}

const fn exits_were_limits_before_this_field() -> OrderType {
    OrderType::Limit
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct Dispatched {
    pub(crate) intent: String,
    pub(crate) phase: BoxPhase,
    pub(crate) leg: usize,
    pub(crate) correlation: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct Acknowledged {
    pub(crate) intent: String,
    pub(crate) phase: BoxPhase,
    pub(crate) leg: usize,
    pub(crate) broker_ref: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct Fill {
    pub(crate) intent: String,
    pub(crate) phase: BoxPhase,
    pub(crate) leg: usize,
    pub(crate) fill_id: String,
    pub(crate) price_units: i64,
    pub(crate) quantity_units: u32,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct Rejected {
    pub(crate) intent: String,
    pub(crate) phase: BoxPhase,
    pub(crate) leg: usize,
    pub(crate) detail: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct Cancelled {
    pub(crate) intent: String,
    pub(crate) phase: BoxPhase,
    pub(crate) leg: usize,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct Established {
    pub(crate) intent: String,
    pub(crate) filled_debit_units: i128,
    pub(crate) entry_charges_units: i128,
    pub(crate) gross_edge_units: i128,
    pub(crate) expected_net_units: i128,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct Aborted {
    pub(crate) intent: String,
    pub(crate) detail: String,
    pub(crate) residual_units: [u32; BOX_LEGS],
    pub(crate) charges_units: i128,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct Settled {
    pub(crate) intent: String,
    pub(crate) reason: ExitReason,
    pub(crate) exit_credit_units: i128,
    pub(crate) charges_incurred_units: i128,
    pub(crate) realised_net_units: i128,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct UnwindIntent {
    pub(crate) intent: String,
    pub(crate) attempt: u32,
    pub(crate) legs: [LegIntent; BOX_LEGS],
    pub(crate) reference_credit_units: i128,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct Unwound {
    pub(crate) intent: String,
    pub(crate) attempt: u32,
    pub(crate) offset_units: [u32; BOX_LEGS],
    pub(crate) residual_units: [u32; BOX_LEGS],
    pub(crate) credit_units: i128,
    pub(crate) charges_units: i128,
    pub(crate) realised_net_units: Option<i128>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct Intervention {
    pub(crate) intent: String,
    pub(crate) detail: String,
    #[serde(default)]
    pub(crate) exit_charges_units: i128,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Event {
    EntryIntent(Box<EntryIntent>),
    ExitIntent(ExitIntent),
    Dispatched(Dispatched),
    Acknowledged(Acknowledged),
    Fill(Fill),
    Rejected(Rejected),
    Cancelled(Cancelled),
    Established(Established),
    Aborted(Aborted),
    Settled(Settled),
    UnwindIntent(UnwindIntent),
    Unwound(Unwound),
    Intervention(Intervention),
}

impl Event {
    pub(crate) fn intent(&self) -> &str {
        match self {
            Self::EntryIntent(record) => &record.intent,
            Self::ExitIntent(record) => &record.intent,
            Self::Dispatched(record) => &record.intent,
            Self::Acknowledged(record) => &record.intent,
            Self::Fill(record) => &record.intent,
            Self::Rejected(record) => &record.intent,
            Self::Cancelled(record) => &record.intent,
            Self::Established(record) => &record.intent,
            Self::Aborted(record) => &record.intent,
            Self::Settled(record) => &record.intent,
            Self::UnwindIntent(record) => &record.intent,
            Self::Unwound(record) => &record.intent,
            Self::Intervention(record) => &record.intent,
        }
    }

    pub(crate) const fn label(&self) -> &'static str {
        match self {
            Self::EntryIntent(_) => "entry_intent",
            Self::ExitIntent(_) => "exit_intent",
            Self::Dispatched(_) => "dispatched",
            Self::Acknowledged(_) => "acknowledged",
            Self::Fill(_) => "fill",
            Self::Rejected(_) => "rejected",
            Self::Cancelled(_) => "cancelled",
            Self::Established(_) => "established",
            Self::Aborted(_) => "aborted",
            Self::Settled(_) => "settled",
            Self::UnwindIntent(_) => "unwind_intent",
            Self::Unwound(_) => "unwound",
            Self::Intervention(_) => "intervention",
        }
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct Record {
    pub(crate) v: u32,
    pub(crate) seq: u64,
    pub(crate) at_ms: i64,
    pub(crate) event: Event,
}

pub(crate) fn intent_id(day: &str, sequence: u64) -> String {
    format!("{day}-{sequence:06}")
}

pub(crate) fn correlation(intent: &str, phase: BoxPhase, attempt: u32, leg: usize) -> String {
    match phase {
        BoxPhase::Entry if attempt == 0 => format!("{intent}-e{leg}"),
        BoxPhase::Entry => format!("{intent}-e{leg}r{attempt}"),
        BoxPhase::Exit => format!("{intent}-x{attempt}{leg}"),
        BoxPhase::Unwind => format!("{intent}-u{attempt}{leg}"),
    }
}

pub(crate) fn fill_id(
    intent: &str,
    phase: BoxPhase,
    attempt: u32,
    leg: usize,
    at: usize,
) -> String {
    format!("{intent}-{}{attempt}{leg}-{at}", phase.label())
}

#[cfg(test)]
#[path = "../../../tests/box_arbitrage/execution/records.rs"]
mod tests;
