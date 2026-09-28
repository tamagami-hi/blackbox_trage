use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::{Duration, Instant};

use reqwest::Client;
use tokio::sync::watch;

use super::table::{BoxKey, Entry, MarginTable, key_space};
use crate::box_arbitrage::strategy::box_math::Direction;
use crate::box_arbitrage::strategy::selection::Selection;
use crate::common::money::Money;
use crate::control::profiles::ProductKind;
use crate::dhan::instruments::segments::ExchangeSegment;
use crate::dhan::margin_calculator::{Asking, Holding, MarginKey, ROTATION_TIMEOUT, fetch};
use crate::dhan::pacing::{Bucket, Pacer, Priority};
use crate::dhan::rate_limit::Refusal;
use crate::market::clock::{self, elapsed_us};
use crate::market_data::snapshot::EvaluationSnapshot;
use crate::server::state::now_millis;

pub(crate) const FAILED_RETRY_MS: i64 = 60_000;
const IDLE_WAIT: Duration = Duration::from_millis(500);

pub(crate) struct Rotation {
    pub(crate) client: Client,
    pub(crate) client_id: String,
    pub(crate) access_token: String,
    pub(crate) segment: ExchangeSegment,
    pub(crate) pacer: Pacer,
    pub(crate) directions: Vec<Direction>,
    pub(crate) product: ProductKind,
    pub(crate) refresh_ms: Option<i64>,
}

pub(crate) struct Observers<Measured, Swept, Failed> {
    pub(crate) measured: Measured,
    pub(crate) swept: Swept,
    pub(crate) failed: Failed,
}

pub(crate) fn next(
    keys: &[(BoxKey, Option<MarginKey>)],
    table: &MarginTable,
    now_ms: i64,
    refresh_ms: Option<i64>,
) -> Option<usize> {
    let mut oldest: Option<(i64, usize)> = None;
    for (at, (key, asked)) in keys.iter().enumerate() {
        if asked.is_none() {
            continue;
        }
        let Some(entry) = table.entry(key) else {
            return Some(at);
        };
        let due = match entry {
            Entry::Failed { attempted_at_ms } => {
                now_ms.saturating_sub(*attempted_at_ms) >= FAILED_RETRY_MS
            }
            Entry::Measured { observed_at_ms, .. } => {
                refresh_ms.is_some_and(|every| now_ms.saturating_sub(*observed_at_ms) >= every)
            }
        };
        if due && oldest.is_none_or(|(at_ms, _)| entry.at_ms() < at_ms) {
            oldest = Some((entry.at_ms(), at));
        }
    }
    oldest.map(|(_, at)| at)
}

pub(crate) fn measured_entry(fetched: &Result<Money, Refusal>, at_ms: i64) -> Option<Entry> {
    match fetched {
        Ok(per_lot) => Some(Entry::Measured {
            per_lot: *per_lot,
            observed_at_ms: at_ms,
        }),
        Err(refusal) if refusal.throttled() => None,
        Err(_) => Some(Entry::Failed {
            attempted_at_ms: at_ms,
        }),
    }
}

fn roll_day(table: &watch::Sender<Arc<MarginTable>>) -> bool {
    let today = clock::ist_day_number(clock::now_seconds());
    if table.borrow().day == today {
        return false;
    }
    table.send_replace(Arc::new(MarginTable::for_day(today)));
    true
}

pub(crate) async fn run<Measured, Swept, Failed>(
    rotation: Rotation,
    mut snapshots: watch::Receiver<Arc<EvaluationSnapshot>>,
    mut selections: watch::Receiver<Arc<Selection>>,
    table: Arc<watch::Sender<Arc<MarginTable>>>,
    mut observers: Observers<Measured, Swept, Failed>,
) where
    Measured: FnMut(u64),
    Swept: FnMut(u64),
    Failed: FnMut(String),
{
    let mut sweep_began: Option<Instant> = None;
    loop {
        if snapshots.has_changed().is_err() {
            return;
        }
        if roll_day(&table) {
            sweep_began = None;
        }
        let snapshot = snapshots.borrow_and_update().clone();
        let selection = Arc::clone(&selections.borrow_and_update());
        let Some(plan) = selection.plan_for(&snapshot) else {
            tokio::select! {
                _ = selections.changed() => {}
                () = tokio::time::sleep(IDLE_WAIT) => {}
            }
            continue;
        };
        let keys = key_space(&snapshot, plan, &rotation.directions, rotation.product);
        let band: BTreeSet<BoxKey> = keys.iter().map(|(key, _)| key.clone()).collect();
        if !table.borrow().holds_band(&band) {
            let banded = table.borrow().banded(band);
            table.send_replace(Arc::new(banded));
        }

        let current = Arc::clone(&table.borrow());
        let Some(at) = next(&keys, &current, now_millis(), rotation.refresh_ms) else {
            if let Some(began) = sweep_began.take() {
                (observers.swept)(elapsed_us(began));
            }
            tokio::select! {
                _ = snapshots.changed() => {}
                () = tokio::time::sleep(IDLE_WAIT) => {}
            }
            continue;
        };
        let Some((key, Some(asked))) = keys.get(at).cloned() else {
            continue;
        };
        sweep_began.get_or_insert_with(Instant::now);
        if !rotation
            .pacer
            .permit(Bucket::of_margin_calculator(), Priority::Background)
            .await
        {
            return;
        }
        let started = Instant::now();
        let fetched = fetch(
            &Asking {
                client: &rotation.client,
                client_id: &rotation.client_id,
                access_token: &rotation.access_token,
                segment: rotation.segment,
                holding: Holding::Alone,
                timeout: ROTATION_TIMEOUT,
            },
            &asked,
        )
        .await;
        (observers.measured)(elapsed_us(started));
        if let Err(refusal) = &fetched {
            (observers.failed)(format!("{}: {}", key.describe(), refusal.detail()));
            if refusal.throttled() {
                rotation
                    .pacer
                    .note_throttled(Bucket::of_margin_calculator())
                    .await;
            }
        }
        let Some(entry) = measured_entry(&fetched, now_millis()) else {
            continue;
        };
        let recorded = table.borrow().recorded(key, entry);
        table.send_replace(Arc::new(recorded));
    }
}

#[cfg(test)]
#[path = "../../../tests/box_arbitrage/margin/rotation.rs"]
mod tests;
