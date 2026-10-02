use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use super::records::MarginBasis;
use super::rewind::RewindReason;
use crate::box_arbitrage::margin::admission::Reservations;
use crate::box_arbitrage::margin::table::BoxKey;
use crate::box_arbitrage::strategy::box_math::{
    BOX_LEGS, ClosingLeg, Direction, EntryBudgets, EntryEconomics, ExitPolicy, ExitReason, Forced,
    LegQuote, OpenBox, Role,
};
use crate::common::depth::Side;
use crate::common::fees::{RateCard, RateCardVersion};
use crate::common::money::{Money, Price, Quantity};
use crate::control::profiles::{ExecutionSettings, OrderType};
use crate::dhan::feed_packets::Depth;
use crate::dhan::orders::updates::OrderUpdate;
use crate::market_data::contract::ContractTerms;

#[derive(Clone, Debug)]
pub(crate) struct BoxIdentity {
    pub(crate) box_key: String,
    pub(crate) symbol: String,
    pub(crate) expiry: String,
    pub(crate) lower_strike_units: i64,
    pub(crate) upper_strike_units: i64,
    pub(crate) security_ids: [i32; BOX_LEGS],
    pub(crate) stock_option: bool,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct MarginHold {
    pub(crate) amount: Money,
    pub(crate) basis: MarginBasis,
    pub(crate) cached: Money,
    pub(crate) headroom: Option<Money>,
    pub(crate) estimate: Option<MarginEstimate>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct MarginEstimate {
    pub(crate) amount: Money,
    pub(crate) observed_at_ms: i64,
}

#[derive(Clone, Debug)]
pub(crate) struct MarginRefusal {
    pub(crate) box_key: String,
    pub(crate) exact: Money,
    pub(crate) headroom: Money,
    pub(crate) held: MarginHeld,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct MarginHeld {
    pub(crate) key: BoxKey,
    pub(crate) quantity_units: u32,
    pub(crate) exact: Money,
    pub(crate) at_ms: i64,
}

impl MarginHeld {
    pub(crate) fn names(&self, key: &BoxKey, quantity_units: u32) -> bool {
        self.quantity_units == quantity_units && self.key == *key
    }

    pub(crate) fn fresh(&self, now_ms: i64, hold_ms: Option<i64>) -> bool {
        hold_ms.is_none_or(|every| now_ms.saturating_sub(self.at_ms) < every)
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct ProposedLeg {
    pub(crate) role: Role,
    pub(crate) side: Side,
    pub(crate) security_id: i32,
    pub(crate) limit: Price,
    pub(crate) reference_turnover: Money,
    pub(crate) depth: Depth,
}

#[derive(Clone, Debug)]
pub(crate) struct EntryProposal {
    pub(crate) identity: BoxIdentity,
    pub(crate) direction: Direction,
    pub(crate) quantity: Quantity,
    pub(crate) width_units: i64,
    pub(crate) legs: [ProposedLeg; BOX_LEGS],
    pub(crate) debit: Money,
    pub(crate) gross_edge: Money,
    pub(crate) entry_charges: Money,
    pub(crate) exit_charge_estimate: Money,
    pub(crate) expected_net: Money,
    pub(crate) rate_card_version: RateCardVersion,
}

impl EntryProposal {
    pub(crate) fn from_economics(
        identity: BoxIdentity,
        economics: &EntryEconomics,
        quotes: &[LegQuote; BOX_LEGS],
    ) -> Self {
        let legs = std::array::from_fn(|at| {
            let leg = &economics.legs[at];
            ProposedLeg {
                role: leg.role,
                side: leg.side,
                security_id: identity.security_ids[at],
                limit: leg.limit_price,
                reference_turnover: leg.summary.turnover,
                depth: quotes[at].depth,
            }
        });
        Self {
            identity,
            direction: economics.direction,
            quantity: economics.quantity,
            width_units: economics.width_units,
            legs,
            debit: economics.debit,
            gross_edge: economics.gross_edge,
            entry_charges: economics.entry_charges,
            exit_charge_estimate: economics.exit_charge_estimate,
            expected_net: economics.expected_net,
            rate_card_version: economics.rate_card_version,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Pricing {
    Touch,
    Depth { pad_percent: u32 },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Quoting {
    pub(crate) tick_size_units: i64,
    pub(crate) pricing: Pricing,
    pub(crate) generation: u32,
    pub(crate) book_revisions: [u64; BOX_LEGS],
}

#[derive(Clone, Debug)]
pub(crate) struct EntryOrder {
    pub(crate) proposal: EntryProposal,
    pub(crate) margin: MarginHold,
    pub(crate) budgets: EntryBudgets,
    pub(crate) execution: ExecutionSettings,
    pub(crate) card: RateCard,
    pub(crate) profile_revision: Option<u64>,
    pub(crate) tick_at: Option<std::time::Instant>,
    pub(crate) quoting: Quoting,
    pub(crate) sources: Option<Box<super::records::EntrySources>>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Refutation {
    pub(crate) security_ids: [i32; BOX_LEGS],
    pub(crate) direction: Direction,
    pub(crate) generation: u32,
    pub(crate) stale: [Option<u64>; BOX_LEGS],
    pub(crate) until_ms: Option<i64>,
}

impl Refutation {
    pub(crate) fn still_holds(
        &self,
        security_ids: [i32; BOX_LEGS],
        direction: Direction,
        generation: u32,
        revisions: [u64; BOX_LEGS],
        now_ms: i64,
    ) -> bool {
        if self.security_ids != security_ids || self.direction != direction {
            return false;
        }
        if let Some(until_ms) = self.until_ms {
            return now_ms < until_ms;
        }
        self.generation == generation
            && self
                .stale
                .iter()
                .zip(revisions)
                .all(|(stale, now)| stale.is_none_or(|at| at == now))
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Refused {
    Entry,
    Exit,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Because {
    Price,
    Unquoted,
    MarginUnmeasured,
}

#[derive(Clone, Debug)]
pub(crate) struct QuoteRefusal {
    pub(crate) box_key: String,
    pub(crate) refused: Refused,
    pub(crate) because: Because,
    pub(crate) refutation: Refutation,
    pub(crate) detail: String,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct ExitBasis {
    pub(crate) position: OpenBox,
    pub(crate) policy: ExitPolicy,
    pub(crate) forced: Forced,
    pub(crate) terms: [ContractTerms; BOX_LEGS],
    pub(crate) generation: u32,
    pub(crate) book_revisions: [u64; BOX_LEGS],
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct UnwindLeg {
    pub(crate) role: Role,
    pub(crate) side: Side,
    pub(crate) security_id: i32,
    pub(crate) quantity_units: u32,
    pub(crate) limit: Option<Price>,
    pub(crate) reference_turnover: Money,
    pub(crate) depth: Depth,
    pub(crate) tick_units: i64,
}

#[derive(Clone, Debug)]
pub(crate) struct UnwindOrder {
    pub(crate) intent: Arc<str>,
    pub(crate) legs: [UnwindLeg; BOX_LEGS],
    pub(crate) reference_credit: Money,
    pub(crate) card: RateCard,
}

#[derive(Clone, Debug)]
pub(crate) struct ExitOrder {
    pub(crate) intent: Arc<str>,
    pub(crate) reason: ExitReason,
    pub(crate) closing: [ClosingLeg; BOX_LEGS],
    pub(crate) security_ids: [i32; BOX_LEGS],
    pub(crate) quotes: [Depth; BOX_LEGS],
    pub(crate) closing_credit: Money,
    pub(crate) exit_charge_estimate: Money,
    pub(crate) net_pnl: Money,
    pub(crate) realisable_net: Money,
    pub(crate) card: RateCard,
    pub(crate) order_type: OrderType,
    pub(crate) aggressive_limit_ticks: u32,
    pub(crate) basis: ExitBasis,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct RetryLeg {
    pub(crate) limit: Price,
    pub(crate) tick_units: i64,
    pub(crate) depth: Depth,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct RetryCheck {
    pub(crate) held: super::share::UnconfirmedBox,
    pub(crate) retry_percent: u32,
    pub(crate) floor_percent: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum RetryBasis {
    Asked,
    GateHolds { net: Money },
    Finishing { net: Money, unwinding: Money },
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct RetryOrder {
    pub(crate) intent: Arc<str>,
    pub(crate) attempt: u32,
    pub(crate) legs: [Option<RetryLeg>; BOX_LEGS],
    pub(crate) check: RetryCheck,
    pub(crate) basis: RetryBasis,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct RetryPaused {
    pub(crate) intent: Arc<str>,
    pub(crate) attempt: u32,
    pub(crate) until_ms: i64,
}

#[derive(Clone, Debug)]
pub(crate) enum Command {
    Enter(Box<EntryOrder>),
    Exit(Box<ExitOrder>),
    Unwind(Box<UnwindOrder>),
    RequestUnwind(Arc<str>),
    RequestExit(Arc<str>),
    BrokerUpdate(Box<OrderUpdate>),
    Verify(Arc<str>),
    Rewind(Arc<str>, RewindReason),
    Retry(Box<RetryOrder>),
    RetryPaused(RetryPaused),
    MarginRefused(Box<MarginRefusal>),
    QuoteRefused(Box<QuoteRefusal>),
}

impl Command {
    pub(crate) fn label(&self) -> &'static str {
        match self {
            Self::Enter(_) => "enter",
            Self::Exit(_) => "exit",
            Self::Unwind(_) => "unwind",
            Self::RequestUnwind(_) => "unwind request",
            Self::RequestExit(_) => "exit request",
            Self::BrokerUpdate(_) => "broker update",
            Self::Verify(_) => "status read",
            Self::Rewind(..) => "rewind",
            Self::Retry(_) => "retry",
            Self::RetryPaused(_) => "retry paused for a quote pause",
            Self::MarginRefused(_) => "exact margin refusal",
            Self::QuoteRefused(_) => "quote refusal",
        }
    }

    pub(crate) fn key(&self) -> &str {
        match self {
            Self::Enter(order) => &order.proposal.identity.box_key,
            Self::Exit(order) => &order.intent,
            Self::Unwind(order) => &order.intent,
            Self::RequestUnwind(intent) | Self::RequestExit(intent) => intent,
            Self::BrokerUpdate(update) => &update.order_id,
            Self::Verify(intent) | Self::Rewind(intent, _) => intent,
            Self::Retry(order) => &order.intent,
            Self::RetryPaused(paused) => &paused.intent,
            Self::MarginRefused(refusal) => &refusal.box_key,
            Self::QuoteRefused(refusal) => &refusal.box_key,
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct ResidualBox {
    pub(crate) intent: Arc<str>,
    pub(crate) security_ids: [i32; BOX_LEGS],
    pub(crate) opened_sides: [Side; BOX_LEGS],
    pub(crate) residual_units: [u32; BOX_LEGS],
    pub(crate) requested: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct HeldPosition {
    pub(crate) intent: Arc<str>,
    pub(crate) position: OpenBox,
    pub(crate) security_ids: [i32; BOX_LEGS],
    pub(crate) expiry_day: Option<i64>,
    pub(crate) opened_at_ms: i64,
    pub(crate) mode: super::records::Mode,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Exposure {
    pub(crate) positions: Vec<HeldPosition>,
    pub(crate) residual: Vec<ResidualBox>,
    pub(crate) live_keys: BTreeSet<Arc<str>>,
    pub(crate) unsettled: BTreeSet<Arc<str>>,
    pub(crate) exit_requested: BTreeSet<Arc<str>>,
    pub(crate) held_legs: BTreeMap<i32, String>,
    pub(crate) live: bool,
    pub(crate) processed: u64,
    pub(crate) orders_in_flight: usize,
    pub(crate) resolved: usize,
    pub(crate) mode: super::records::Mode,
    pub(crate) unconfirmed: Vec<super::share::UnconfirmedBox>,
    pub(crate) matched_updates: u64,
    pub(crate) realised_log: Vec<(i64, Money)>,
    pub(crate) live_held: Option<Money>,
    pub(crate) live_mid_way: bool,
    pub(crate) reservations: Arc<Reservations>,
    pub(crate) refuted: Vec<Refutation>,
    pub(crate) margin_held: Vec<MarginHeld>,
}

impl Exposure {
    pub(crate) fn is_live(&self, box_key: &str) -> bool {
        self.live_keys.contains(box_key)
    }

    pub(crate) fn holds_underlying(&self, symbol: &str) -> bool {
        self.live_keys
            .iter()
            .any(|key| super::line::names_underlying(key, symbol))
    }

    pub(crate) fn refutes(
        &self,
        security_ids: [i32; BOX_LEGS],
        direction: Direction,
        generation: u32,
        revisions: [u64; BOX_LEGS],
        now_ms: i64,
    ) -> bool {
        self.refuted
            .iter()
            .any(|held| held.still_holds(security_ids, direction, generation, revisions, now_ms))
    }

    pub(crate) fn exposed(&self) -> bool {
        !self.positions.is_empty() || !self.residual.is_empty()
    }
}
