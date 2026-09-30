use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use serde::Serialize;
use tokio::sync::watch;

use super::{EngineState, now_millis};
use crate::box_arbitrage::margin::agreement::{Agreement, Disagreement};
use crate::common::money::format_units;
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

    pub(crate) fn latest_snapshot(&self) -> Option<Arc<EvaluationSnapshot>> {
        self.wire.depth.latest()
    }
}

#[derive(Debug)]
pub(crate) struct AgreementCells {
    compared: AtomicU64,
    touch_agreed: AtomicU64,
    five_agreed: AtomicU64,
    both_passed: AtomicU64,
    both_refused: AtomicU64,
    deep_passed_quote_refused: AtomicU64,
    deep_refused_quote_passed: AtomicU64,
    not_comparable: AtomicU64,
    last_disagreement: watch::Sender<Option<Disagreement>>,
}

impl Default for AgreementCells {
    fn default() -> Self {
        Self {
            compared: AtomicU64::new(0),
            touch_agreed: AtomicU64::new(0),
            five_agreed: AtomicU64::new(0),
            both_passed: AtomicU64::new(0),
            both_refused: AtomicU64::new(0),
            deep_passed_quote_refused: AtomicU64::new(0),
            deep_refused_quote_passed: AtomicU64::new(0),
            not_comparable: AtomicU64::new(0),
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
pub(crate) struct AtQuoteView {
    pub(crate) compared: u64,
    pub(crate) touch_agreed: u64,
    pub(crate) touch_agreed_percent: Option<String>,
    pub(crate) five_agreed: u64,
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

impl AgreementCells {
    fn cells(&self) -> [&AtomicU64; 8] {
        [
            &self.compared,
            &self.touch_agreed,
            &self.five_agreed,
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
            agreement.touch_agreed,
            agreement.five_agreed,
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
        if let Some(last) = agreement.last_disagreement {
            self.last_disagreement.send_replace(Some(last));
        }
    }

    pub(crate) fn view(&self) -> AtQuoteView {
        let [
            compared,
            touch_agreed,
            five_agreed,
            both_passed,
            both_refused,
            deep_passed_quote_refused,
            deep_refused_quote_passed,
            not_comparable,
        ] = self.cells().map(|cell| cell.load(Ordering::Relaxed));
        let last = *self.last_disagreement.borrow();
        AtQuoteView {
            compared,
            touch_agreed,
            touch_agreed_percent: (compared > 0)
                .then(|| format!("{:.1}", touch_agreed as f64 * 100.0 / compared as f64)),
            five_agreed,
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
