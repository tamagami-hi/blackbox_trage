use std::collections::BTreeMap;

use serde::Serialize;

use crate::box_arbitrage::watcher::evaluator::Detection;
use crate::common::money::{Money, format_rupees, format_units};

pub(crate) const PUBLISHED_OPPORTUNITIES: usize = 50;

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub(crate) struct OpportunityRow {
    pub(crate) symbol: String,
    pub(crate) expiry: String,
    pub(crate) detections: u64,
    pub(crate) qualified_last: usize,
    pub(crate) best_net: String,
    pub(crate) last_net: String,
    pub(crate) best_box: String,
    pub(crate) first_seen_ms: i64,
    pub(crate) last_seen_ms: i64,
    pub(crate) in_latest_pass: bool,
}

#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct OpportunitiesView {
    pub(crate) underlyings: usize,
    pub(crate) rows: Vec<OpportunityRow>,
}

#[derive(Clone, Debug)]
struct Entry {
    symbol: String,
    expiry: String,
    detections: u64,
    qualified_last: usize,
    best_net: Money,
    last_net: Money,
    best_box: String,
    first_seen_ms: i64,
    last_seen_ms: i64,
}

#[derive(Debug, Default)]
pub(crate) struct Ledger {
    entries: BTreeMap<(String, String), Entry>,
    latest_pass_ms: i64,
}

fn describe(found: &Detection) -> String {
    format!(
        "{}/{} {}",
        format_units(i128::from(found.lower_strike_units)),
        format_units(i128::from(found.upper_strike_units)),
        found.direction.label()
    )
}

impl Ledger {
    pub(crate) fn absorb(&mut self, detected: &[Detection], now_ms: i64) -> OpportunitiesView {
        if !detected.is_empty() {
            self.latest_pass_ms = now_ms;
        }
        for found in detected {
            let key = (found.symbol.to_string(), found.expiry.to_string());
            let entry = self.entries.entry(key).or_insert_with(|| Entry {
                symbol: found.symbol.to_string(),
                expiry: found.expiry.to_string(),
                detections: 0,
                qualified_last: 0,
                best_net: found.best_net,
                last_net: found.best_net,
                best_box: describe(found),
                first_seen_ms: now_ms,
                last_seen_ms: now_ms,
            });
            entry.detections += 1;
            entry.qualified_last = found.qualified;
            entry.last_net = found.best_net;
            entry.last_seen_ms = now_ms;
            if found.best_net > entry.best_net {
                entry.best_net = found.best_net;
                entry.best_box = describe(found);
            }
        }
        self.view()
    }

    fn view(&self) -> OpportunitiesView {
        let mut rows: Vec<&Entry> = self.entries.values().collect();
        rows.sort_by(|left, right| {
            right
                .last_seen_ms
                .cmp(&left.last_seen_ms)
                .then(right.best_net.cmp(&left.best_net))
        });
        OpportunitiesView {
            underlyings: self.entries.len(),
            rows: rows
                .into_iter()
                .take(PUBLISHED_OPPORTUNITIES)
                .map(|entry| OpportunityRow {
                    symbol: entry.symbol.clone(),
                    expiry: entry.expiry.clone(),
                    detections: entry.detections,
                    qualified_last: entry.qualified_last,
                    best_net: format_rupees(entry.best_net),
                    last_net: format_rupees(entry.last_net),
                    best_box: entry.best_box.clone(),
                    first_seen_ms: entry.first_seen_ms,
                    last_seen_ms: entry.last_seen_ms,
                    in_latest_pass: entry.last_seen_ms == self.latest_pass_ms,
                })
                .collect(),
        }
    }

    pub(crate) fn clear(&mut self) {
        self.entries.clear();
        self.latest_pass_ms = 0;
    }
}

#[cfg(test)]
#[path = "../../../tests/server/state/opportunities.rs"]
mod tests;
