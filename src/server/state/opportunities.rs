use std::collections::BTreeMap;

use serde::Serialize;

use super::FEED_SILENCE_LIMIT_MS;
use crate::box_arbitrage::margin::budget::Budget;
use crate::box_arbitrage::watcher::evaluator::{Detection, Qualifying};
use crate::box_arbitrage::watcher::scheduler::WatcherStats;
use crate::common::money::{Money, format_rupees, format_units};
use crate::control::RunState;

pub(crate) const PUBLISHED_OPPORTUNITIES: usize = 50;

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub(crate) struct OpportunityRow {
    pub(crate) symbol: String,
    pub(crate) expiry: String,
    pub(crate) best_box: String,
    pub(crate) direction: &'static str,
    pub(crate) quantity: u32,
    pub(crate) expected_net: String,
    pub(crate) gross_edge: String,
    pub(crate) margin_required: String,
    pub(crate) qualified: usize,
    pub(crate) qualifying_since_ms: i64,
    pub(crate) share_of_gate_percent: Option<i64>,
    pub(crate) status: &'static str,
}

#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct OpportunitiesView {
    pub(crate) qualifying: usize,
    pub(crate) near: usize,
    pub(crate) pass_at_ms: i64,
    pub(crate) empty_reason: Option<String>,
    pub(crate) rows: Vec<OpportunityRow>,
}

#[derive(Debug, Default)]
pub(crate) struct Streaks {
    since: BTreeMap<(String, String, String), i64>,
}

fn describe(found: &Detection) -> String {
    format!(
        "{}/{}",
        format_units(i128::from(found.lower_strike_units)),
        format_units(i128::from(found.upper_strike_units))
    )
}

impl Streaks {
    pub(crate) fn absorb(&mut self, detected: &[Detection], now_ms: i64) -> OpportunitiesView {
        let mut current = BTreeMap::new();
        let mut ordered: Vec<(i64, i128, OpportunityRow)> = Vec::with_capacity(detected.len());
        for found in detected {
            let best_box = describe(found);
            let key = (
                found.symbol.to_string(),
                found.expiry.to_string(),
                format!("{best_box} {}", found.direction.label()),
            );
            let since = self.since.get(&key).copied().unwrap_or(now_ms);
            current.insert(key, since);
            ordered.push((
                since,
                found.best_net.units(),
                OpportunityRow {
                    symbol: found.symbol.to_string(),
                    expiry: found.expiry.to_string(),
                    best_box,
                    direction: found.direction.label(),
                    quantity: found.quantity.units(),
                    expected_net: format_rupees(found.best_net),
                    gross_edge: format_rupees(found.gross_edge),
                    margin_required: format_rupees(found.margin_required),
                    qualified: found.qualified,
                    qualifying_since_ms: since,
                    share_of_gate_percent: share_of_gate(found.best_net, found.entry_gate),
                    status: found.status.label(),
                },
            ));
        }
        self.since = current;
        ordered.sort_by(|left, right| right.0.cmp(&left.0).then(right.1.cmp(&left.1)));

        let near = detected
            .iter()
            .filter(|found| found.status == Qualifying::Near)
            .count();
        OpportunitiesView {
            qualifying: detected.len() - near,
            near,
            pass_at_ms: now_ms,
            empty_reason: None,
            rows: ordered
                .into_iter()
                .take(PUBLISHED_OPPORTUNITIES)
                .map(|(_, _, row)| row)
                .collect(),
        }
    }

    pub(crate) fn clear(&mut self) {
        self.since.clear();
    }
}

fn share_of_gate(net: Money, gate: Money) -> Option<i64> {
    if !gate.is_positive() {
        return None;
    }
    let share = net.units().checked_mul(100)?.checked_div(gate.units())?;
    i64::try_from(share).ok()
}

pub(crate) fn empty_reason(
    stats: &WatcherStats,
    budget: Budget,
    committed: Option<Money>,
    feed_age_ms: Option<u64>,
) -> String {
    if let Some(age) = feed_age_ms.filter(|age| *age > FEED_SILENCE_LIMIT_MS) {
        return format!(
            "the feed is stale: no frame for {} s, so no book is priced",
            age / 1_000
        );
    }
    if stats.live_needs_depth {
        return "live trading enters only on the depth-aware arm, so this profile's touch-only \
                pricing proposes nothing"
            .to_owned();
    }
    if matches!(stats.run_state, RunState::Draining(_)) {
        return "entries are closed: the engine is draining what is open".to_owned();
    }
    if stats.past_entries_stop {
        return "entries are closed: the pass is past the profile's entry stop".to_owned();
    }
    let admission = &stats.admission;
    let priced = stats.touch.evaluated + stats.depth.evaluated;
    let blocked =
        admission.insufficient_headroom + admission.margin_unknown + admission.margin_pending > 0;
    if admission.entries_stopped || (priced == 0 && blocked) {
        return format!(
            "Margin Sense admitted nothing: {}",
            headroom(budget, committed)
        );
    }
    let gate = "no box cleared the entry gate on this pass";
    let Some(best) = stats.depth.best_net_units.or(stats.touch.best_net_units) else {
        return gate.to_owned();
    };
    let left_out = if admission.insufficient_headroom > 0 {
        format!(
            "; {} boxes over the headroom were not priced",
            admission.insufficient_headroom
        )
    } else {
        String::new()
    };
    format!(
        "{gate}: the best expected net was {}{left_out}",
        format_units(best)
    )
}

fn headroom(budget: Budget, committed: Option<Money>) -> String {
    let Some(binding) = budget.authoritative() else {
        return "there is no authoritative budget, so nothing is admitted".to_owned();
    };
    let held = committed.unwrap_or(Money::ZERO);
    match binding.sub(held) {
        Some(left) => format!(
            "{} of headroom, {} committed against {}",
            format_rupees(left),
            format_rupees(held),
            format_rupees(binding)
        ),
        None => format!(
            "the headroom under {} does not fit the money type",
            format_rupees(binding)
        ),
    }
}

#[cfg(test)]
#[path = "../../../tests/server/state/opportunities.rs"]
mod tests;
