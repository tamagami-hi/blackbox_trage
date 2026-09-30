use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use serde::Serialize;
use tokio::sync::watch;

use super::{EngineState, now_millis};
use crate::box_arbitrage::margin::agreement::{Agreement, Disagreement};
use crate::common::money::{Money, format_inr, format_units};
use crate::market_data::snapshot::EvaluationSnapshot;
use crate::market_data::state::TouchTally;
use crate::metrics::leads::{Lead, LeadRing};
use crate::metrics::rates::SecondCount;

#[derive(Debug, Default)]
pub(crate) struct TouchCells {
    depth_rate: SecondCount,
    main_rate: SecondCount,
    depth_touches: AtomicU64,
    main_touches: AtomicU64,
    matched: AtomicU64,
    missed_by_depth: AtomicU64,
    missed_by_main: AtomicU64,
    leads: LeadRing,
}

#[derive(Clone, Copy, Debug, Default, Serialize)]
pub(crate) struct RealTimeView {
    pub(crate) compared: usize,
    pub(crate) depth_updates_last_second: u64,
    pub(crate) main_updates_last_second: u64,
    pub(crate) depth_touches: u64,
    pub(crate) main_touches: u64,
    pub(crate) matched: u64,
    pub(crate) missed_by_depth: u64,
    pub(crate) missed_by_main: u64,
    pub(crate) lead_us: Lead,
}

impl TouchCells {
    pub(crate) fn counted(&self, tally: &TouchTally, second: i64) {
        self.depth_rate.add(tally.depth_updates, second);
        self.main_rate.add(tally.main_updates, second);
        for (cell, count) in [
            (&self.depth_touches, tally.depth_touches),
            (&self.main_touches, tally.main_touches),
            (&self.matched, tally.matched),
            (&self.missed_by_depth, tally.missed_by_depth),
            (&self.missed_by_main, tally.missed_by_main),
        ] {
            if count > 0 {
                cell.fetch_add(count, Ordering::Relaxed);
            }
        }
        for lead in &tally.leads_us {
            self.leads.record(*lead);
        }
    }

    pub(crate) fn view(&self, second: i64, compared: usize) -> RealTimeView {
        RealTimeView {
            compared,
            depth_updates_last_second: self.depth_rate.last_second(second),
            main_updates_last_second: self.main_rate.last_second(second),
            depth_touches: self.depth_touches.load(Ordering::Relaxed),
            main_touches: self.main_touches.load(Ordering::Relaxed),
            matched: self.matched.load(Ordering::Relaxed),
            missed_by_depth: self.missed_by_depth.load(Ordering::Relaxed),
            missed_by_main: self.missed_by_main.load(Ordering::Relaxed),
            lead_us: self.leads.lead(),
        }
    }
}

impl EngineState {
    pub(crate) fn touched(&self, tally: &TouchTally) {
        self.wire
            .touches
            .counted(tally, now_millis().div_euclid(1_000));
    }

    pub(crate) fn agreed(&self, agreement: &Agreement) {
        self.wire.agreement.counted(agreement);
    }

    pub(crate) fn margin_gapped(&self, basis_points: i64) {
        self.wire.margin_gaps.record(basis_points);
    }

    pub(crate) fn latest_snapshot(&self) -> Option<Arc<EvaluationSnapshot>> {
        self.wire.depth.latest()
    }
}

#[derive(Debug)]
pub(crate) struct AgreementCells {
    compared: AtomicU64,
    both_passed: AtomicU64,
    both_refused: AtomicU64,
    deep_passed_quote_refused: AtomicU64,
    deep_refused_quote_passed: AtomicU64,
    not_comparable: AtomicU64,
    touch_gaps: LeadRing,
    net_gaps: LeadRing,
    deep_ages_us: LeadRing,
    last_disagreement: watch::Sender<Option<Disagreement>>,
}

impl Default for AgreementCells {
    fn default() -> Self {
        Self {
            compared: AtomicU64::new(0),
            both_passed: AtomicU64::new(0),
            both_refused: AtomicU64::new(0),
            deep_passed_quote_refused: AtomicU64::new(0),
            deep_refused_quote_passed: AtomicU64::new(0),
            not_comparable: AtomicU64::new(0),
            touch_gaps: LeadRing::default(),
            net_gaps: LeadRing::default(),
            deep_ages_us: LeadRing::default(),
            last_disagreement: watch::Sender::new(None),
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct DisagreementView {
    pub(crate) security_id: i32,
    pub(crate) quote_bid: Option<String>,
    pub(crate) quote_ask: Option<String>,
    pub(crate) deep_bid: Option<String>,
    pub(crate) deep_ask: Option<String>,
    pub(crate) at_ms: i64,
}

#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct GapView {
    pub(crate) p50: Option<String>,
    pub(crate) p90: Option<String>,
    pub(crate) samples: usize,
}

#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct AtQuoteView {
    pub(crate) compared: u64,
    pub(crate) touch_gap: GapView,
    pub(crate) net_gap: GapView,
    pub(crate) deep_age_ms: Lead,
    pub(crate) both_passed: u64,
    pub(crate) both_refused: u64,
    pub(crate) deep_passed_quote_refused: u64,
    pub(crate) deep_refused_quote_passed: u64,
    pub(crate) not_comparable: u64,
    pub(crate) last_disagreement: Option<DisagreementView>,
}

fn price(units: Option<i64>) -> Option<String> {
    units.map(|units| format_units(i128::from(units)))
}

fn inr(units: Option<i64>) -> Option<String> {
    units.map(|units| format_inr(Money::from_units(i128::from(units))))
}

fn gap(ring: &LeadRing) -> GapView {
    let lead = ring.lead();
    GapView {
        p50: inr(lead.p50),
        p90: inr(lead.p90),
        samples: lead.samples,
    }
}

fn percent(basis_points: Option<i64>) -> Option<String> {
    basis_points.map(|basis_points| {
        let sign = if basis_points < 0 { "-" } else { "+" };
        let whole = basis_points.unsigned_abs();
        format!("{sign}{}.{:02}%", whole / 100, whole % 100)
    })
}

pub(crate) fn percent_gap(ring: &LeadRing) -> GapView {
    let lead = ring.lead();
    GapView {
        p50: percent(lead.p50),
        p90: percent(lead.p90),
        samples: lead.samples,
    }
}

fn clamped(units: i128) -> i64 {
    i64::try_from(units).unwrap_or(if units < 0 { i64::MIN } else { i64::MAX })
}

impl AgreementCells {
    fn cells(&self) -> [&AtomicU64; 6] {
        [
            &self.compared,
            &self.both_passed,
            &self.both_refused,
            &self.deep_passed_quote_refused,
            &self.deep_refused_quote_passed,
            &self.not_comparable,
        ]
    }

    pub(crate) fn counted(&self, agreement: &Agreement) {
        let counts = [
            agreement.compared,
            agreement.both_passed,
            agreement.both_refused,
            agreement.deep_passed_quote_refused,
            agreement.deep_refused_quote_passed,
            agreement.not_comparable,
        ];
        for (cell, count) in self.cells().into_iter().zip(counts) {
            if count > 0 {
                cell.fetch_add(count, Ordering::Relaxed);
            }
        }
        for touch in &agreement.touch_gaps {
            self.touch_gaps.record(*touch);
        }
        for net in &agreement.net_gaps {
            self.net_gaps.record(clamped(*net));
        }
        for age in &agreement.deep_ages_us {
            self.deep_ages_us
                .record(i64::try_from(*age).unwrap_or(i64::MAX));
        }
        if let Some(last) = agreement.last_disagreement {
            self.last_disagreement.send_replace(Some(last));
        }
    }

    pub(crate) fn view(&self) -> AtQuoteView {
        let [
            compared,
            both_passed,
            both_refused,
            deep_passed_quote_refused,
            deep_refused_quote_passed,
            not_comparable,
        ] = self.cells().map(|cell| cell.load(Ordering::Relaxed));
        let last = *self.last_disagreement.borrow();
        let ages = self.deep_ages_us.lead();
        AtQuoteView {
            compared,
            touch_gap: gap(&self.touch_gaps),
            net_gap: gap(&self.net_gaps),
            deep_age_ms: Lead {
                p50: ages.p50.map(|us| us / 1_000),
                p90: ages.p90.map(|us| us / 1_000),
                samples: ages.samples,
            },
            both_passed,
            both_refused,
            deep_passed_quote_refused,
            deep_refused_quote_passed,
            not_comparable,
            last_disagreement: last.map(|last| DisagreementView {
                security_id: last.security_id,
                quote_bid: price(last.quote[0]),
                quote_ask: price(last.quote[1]),
                deep_bid: price(last.deep[0]),
                deep_ask: price(last.deep[1]),
                at_ms: last.at_ms,
            }),
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/server/state/trust.rs"]
mod tests;
