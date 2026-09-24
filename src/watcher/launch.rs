use std::sync::Arc;
use std::time::Instant;

use tokio::sync::watch;
use tokio::task::JoinHandle;

use super::config::WatcherConfig;
use super::cycle::run;
use super::dispatch::Dispatch;
use super::scheduler::Watcher;
use crate::collector::totals;
use crate::dhan_api::instruments::segments::ExchangeSegment;
use crate::dhan_api::pacing::Pacer;
use crate::execution::orders::Exposure;
use crate::margin::budget::Ledger;
use crate::margin::rotation::{self, Observers, Rotation};
use crate::market_data::snapshot::EvaluationSnapshot;
use crate::server::engine::ExecutionChannels;
use crate::server::state::{EngineState, EventKind};
use crate::strategy::selector::Selector;
use crate::telegram::{Notice, Topic};

pub(crate) struct Launch<'parts> {
    pub(crate) state: &'parts EngineState,
    pub(crate) client_id: &'parts str,
    pub(crate) access_token: &'parts str,
    pub(crate) pacer: &'parts Pacer,
    pub(crate) channels: &'parts ExecutionChannels,
    pub(crate) snapshots: &'parts watch::Receiver<Arc<EvaluationSnapshot>>,
    pub(crate) since: Instant,
}

async fn realised_before_today(state: &EngineState, since_ms: i64) -> Option<Ledger> {
    let today = match crate::market::ist_today() {
        Ok(today) => today,
        Err(error) => {
            report(state, format!("today's date is unreadable: {error:#}"));
            return None;
        }
    };
    let read = tokio::task::spawn_blocking(move || totals::realised_before_today(&today, since_ms))
        .await
        .map_err(|error| format!("the read did not finish: {error}"))
        .and_then(|read| read);
    match read {
        Ok(ledger) => Some(ledger),
        Err(detail) => {
            report(state, detail);
            None
        }
    }
}

fn report(state: &EngineState, detail: String) {
    Notice::problem(
        Topic::Margin,
        "profit and loss realised before today could not be read",
    )
    .error(detail.clone())
    .next(
        "a budget that follows realised profit or loss is unknown, so it admits no entry until \
         the journals read; an entered budget with both switches off is unaffected",
    )
    .send();
    let detail = format!(
        "profit and loss realised before today could not be read, so a budget that follows \
         it is unknown and admits no entry: {detail}"
    );
    eprintln!("{detail}");
    state.note(EventKind::Problem, detail);
}

pub(crate) async fn launch(parts: &Launch<'_>) -> Option<JoinHandle<()>> {
    let state = parts.state;
    let Some(profile) = state.active_profile().await else {
        state.watcher_unconfigured();
        println!("Box evaluation is off: no profile revision is active");
        return None;
    };
    let revision = state.active_revision().await;
    let config = WatcherConfig::from_profile(&profile);
    let selector = Selector::new(Some(config.band));
    let observer = state.clone();
    let arm = config.authorising_arm();
    let heartbeat = config.heartbeat;
    let table = state.margin_table();
    let measuring = state.clone();
    let sweeping = state.clone();
    let failing = state.clone();
    drop(tokio::spawn(rotation::run(
        Rotation {
            client: reqwest::Client::new(),
            client_id: parts.client_id.to_owned(),
            access_token: parts.access_token.to_owned(),
            segment: ExchangeSegment::NseFno,
            pacer: parts.pacer.clone(),
            band: config.band,
            directions: config.directions(),
            product: config.product,
            refresh_ms: (profile.margin.refresh_seconds > 0)
                .then(|| i64::from(profile.margin.refresh_seconds) * 1_000),
        },
        parts.snapshots.clone(),
        Arc::clone(&table),
        Observers {
            measured: move |micros| measuring.margin_call_measured(micros),
            swept: move |micros| sweeping.margin_sweep_measured(micros),
            failed: move |detail: String| failing.margin_failed(&detail),
        },
    )));
    let since_ms = state.budget_since_ms().await.unwrap_or(i64::MIN);
    let exposure: watch::Receiver<Arc<Exposure>> = parts.channels.exposure.clone();
    let watcher = Watcher::new(
        config,
        profile.margin,
        state.authority(),
        exposure,
        parts.channels.commands.clone(),
    )
    .with_margin(table.subscribe())
    .accumulating(since_ms, realised_before_today(state, since_ms).await)
    .for_revision(revision);
    println!(
        "Box evaluation is on: r{} band {}, {} arm authorising",
        revision.map_or_else(|| "?".to_owned(), |value| value.to_string()),
        config.band.label(),
        arm.label()
    );
    let dispatch = Dispatch {
        commands: parts.channels.commands.clone(),
        execution: profile.execution,
        budgets: config.budgets,
        card: config.card,
        profile_revision: revision,
    };
    Some(tokio::spawn(run(
        parts.snapshots.clone(),
        heartbeat,
        watcher,
        selector,
        parts.since,
        dispatch,
        move |outcome, stats, selector, budget, committed| {
            observer.watcher_evaluated(arm, stats, selector, outcome, budget, committed);
        },
    )))
}
