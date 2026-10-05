use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::{Duration, Instant};

use futures_util::future::join_all;
use reqwest::Client;
use tokio::sync::watch;

use super::FAILED_RETRY_MS;
use super::table::{BoxKey, Entry, MarginTable, key_space};
use crate::box_arbitrage::execution::orders::Exposure;
use crate::box_arbitrage::execution::records::Mode;
use crate::box_arbitrage::strategy::box_math::Direction;
use crate::box_arbitrage::strategy::selection::Selection;
use crate::common::money::Money;
use crate::control::profiles::ProductKind;
use crate::dhan::accounts::{self, Lane, Missed, take_turn};
use crate::dhan::dhan_oauth::DhanCredentials;
use crate::dhan::instruments::segments::ExchangeSegment;
use crate::dhan::margin_calculator::{Asking, Holding, MarginKey, ROTATION_TIMEOUT, fetch};
use crate::dhan::pacing::{Bucket, Pacer, Priority};
use crate::dhan::rate_limit::Refusal;
use crate::market::clock::{self, elapsed_us};
use crate::market_data::snapshot::EvaluationSnapshot;
use crate::server::state::now_millis;

const IDLE_WAIT: Duration = Duration::from_millis(500);
pub(crate) const BATCH: usize = 8;
pub(crate) const BATCH_SPACING: Duration = Duration::from_millis(1_100);

pub(crate) struct Rotation {
    pub(crate) client: Client,
    pub(crate) segment: ExchangeSegment,
    pub(crate) pacer: Pacer,
    pub(crate) directions: Vec<Direction>,
    pub(crate) product: ProductKind,
    pub(crate) refresh_ms: Option<i64>,
    pub(crate) cover: watch::Sender<Duration>,
    pub(crate) stock_options_live: bool,
    pub(crate) exposure: watch::Receiver<Arc<Exposure>>,
}

pub(crate) struct Observers<Measured, Swept, Failed> {
    pub(crate) measured: Measured,
    pub(crate) swept: Swept,
    pub(crate) failed: Failed,
}

pub(crate) fn due(
    keys: &[(BoxKey, Option<MarginKey>)],
    table: &MarginTable,
    now_ms: i64,
    refresh_ms: Option<i64>,
) -> Vec<usize> {
    let mut unmeasured = Vec::new();
    let mut stale: Vec<(i64, usize)> = Vec::new();
    for (at, (key, asked)) in keys.iter().enumerate() {
        if asked.is_none() {
            continue;
        }
        let Some(entry) = table.entry(key) else {
            unmeasured.push(at);
            continue;
        };
        let due = match entry {
            Entry::Failed { attempted_at_ms } => {
                now_ms.saturating_sub(*attempted_at_ms) >= FAILED_RETRY_MS
            }
            Entry::Measured { observed_at_ms, .. } => {
                refresh_ms.is_some_and(|every| now_ms.saturating_sub(*observed_at_ms) >= every)
            }
        };
        if due {
            stale.push((entry.at_ms(), at));
        }
    }
    stale.sort_unstable();
    unmeasured
        .into_iter()
        .chain(stale.into_iter().map(|(_, at)| at))
        .take(BATCH * crate::dhan::accounts::count() as usize)
        .collect()
}

pub(crate) fn for_live(
    keys: Vec<(BoxKey, Option<MarginKey>)>,
    snapshot: &EvaluationSnapshot,
    index_only: bool,
) -> Vec<(BoxKey, Option<MarginKey>)> {
    if !index_only {
        return keys;
    }
    let stocks: BTreeSet<&str> = snapshot
        .underlyings
        .iter()
        .filter(|underlying| underlying.stock_option)
        .map(|underlying| underlying.symbol.as_ref())
        .collect();
    keys.into_iter()
        .filter(|(key, _)| !stocks.contains(key.symbol.as_ref()))
        .collect()
}

pub(crate) fn batch_wait(since_last: Option<Duration>) -> Duration {
    since_last.map_or(Duration::ZERO, |elapsed| {
        BATCH_SPACING.saturating_sub(elapsed)
    })
}

pub(crate) fn cover_time(added: usize) -> Duration {
    let batch = BATCH * crate::dhan::accounts::count() as usize;
    BATCH_SPACING.saturating_mul(u32::try_from(added.div_ceil(batch)).unwrap_or(u32::MAX))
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
    let mut last_batch: Option<tokio::time::Instant> = None;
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
        let index_only =
            !rotation.stock_options_live && rotation.exposure.borrow().mode == Mode::Live;
        let keys = for_live(
            key_space(&snapshot, plan, &rotation.directions, rotation.product),
            &snapshot,
            index_only,
        );
        let band: BTreeSet<BoxKey> = keys.iter().map(|(key, _)| key.clone()).collect();
        if !table.borrow().holds_band(&band) {
            let added = table.borrow().added_by(&band);
            rotation.cover.send_replace(cover_time(added));
            let banded = table.borrow().banded(band);
            table.send_replace(Arc::new(banded));
        }

        let current = Arc::clone(&table.borrow());
        let picked = due(&keys, &current, now_millis(), rotation.refresh_ms);
        if picked.is_empty() {
            if let Some(began) = sweep_began.take() {
                (observers.swept)(elapsed_us(began));
            }
            tokio::select! {
                _ = snapshots.changed() => {}
                () = tokio::time::sleep(IDLE_WAIT) => {}
            }
            continue;
        }
        tokio::time::sleep(batch_wait(last_batch.map(|began| began.elapsed()))).await;
        sweep_began.get_or_insert_with(Instant::now);
        last_batch = Some(tokio::time::Instant::now());
        let asking: Vec<(BoxKey, MarginKey)> = picked
            .into_iter()
            .filter_map(|at| match keys.get(at).cloned() {
                Some((key, Some(asked))) => Some((key, asked)),
                _ => None,
            })
            .collect();
        let answers = join_all(asking.iter().map(|(_, asked)| permitted(&rotation, asked))).await;
        let Some(answers) = answers.into_iter().collect::<Option<Vec<_>>>() else {
            return;
        };
        let mut recorded = Arc::clone(&table.borrow());
        let mut throttled: Vec<Bucket> = Vec::new();
        for ((key, _), (bucket, micros, fetched)) in asking.into_iter().zip(answers) {
            (observers.measured)(micros);
            if let Err(refusal) = &fetched {
                (observers.failed)(format!("{}: {}", key.describe(), refusal.detail()));
                if refusal.throttled() && !throttled.contains(&bucket) {
                    throttled.push(bucket);
                }
            }
            if let Some(entry) = measured_entry(&fetched, now_millis()) {
                recorded = Arc::new(recorded.recorded(key, entry));
            }
        }
        table.send_replace(recorded);
        for bucket in throttled {
            rotation.pacer.note_throttled(bucket).await;
        }
    }
}

async fn permitted(
    rotation: &Rotation,
    asked: &MarginKey,
) -> Option<(Bucket, u64, Result<Money, Refusal>)> {
    let turn = match take_turn(
        &rotation.pacer,
        Lane::MarginEstimate,
        Priority::Background,
        Duration::MAX,
    )
    .await
    {
        Ok(turn) => turn,
        Err(Missed::NoSession) => {
            return Some((
                Bucket::of_margin_calculator(),
                0,
                Err(Refusal::Failed("no Dhan session is cached".to_owned())),
            ));
        }
        Err(Missed::NoPermit) => return None,
    };
    let (micros, fetched) = measure(rotation, asked, &turn.credentials).await;
    if let Err(refusal) = &fetched
        && refusal.denied()
    {
        accounts::denied(turn.account, refusal.detail());
    }
    Some((turn.bucket, micros, fetched))
}

async fn measure(
    rotation: &Rotation,
    asked: &MarginKey,
    credentials: &DhanCredentials,
) -> (u64, Result<Money, Refusal>) {
    let started = Instant::now();
    let fetched = fetch(
        &Asking {
            client: &rotation.client,
            client_id: &credentials.client_id,
            access_token: &credentials.access_token,
            segment: rotation.segment,
            holding: Holding::Alone,
            timeout: ROTATION_TIMEOUT,
        },
        asked,
    )
    .await;
    (elapsed_us(started), fetched)
}

#[cfg(test)]
#[path = "../../../tests/box_arbitrage/margin/rotation.rs"]
mod tests;
