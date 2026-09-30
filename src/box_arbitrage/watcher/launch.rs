use std::sync::Arc;
use std::time::{Duration, Instant};

use tokio::runtime::Handle;
use tokio::sync::watch;
use tokio::task::JoinHandle;

use super::config::WatcherConfig;
use super::cycle::run;
use super::dispatch::Dispatch;
use super::scheduler::Watcher;
use super::watchlist::{Watched, Watchlist, watched_boxes};
use crate::box_arbitrage::execution::orders::Exposure;
use crate::box_arbitrage::margin::budget::Ledgers;
use crate::box_arbitrage::margin::funds::{self, FundReader, FundState};
use crate::box_arbitrage::margin::rotation::{self, Observers, Rotation};
use crate::box_arbitrage::strategy::selection::{self, Selection};
use crate::box_arbitrage::strategy::selector::{ScanBand, Selector};
use crate::collector::totals;
use crate::control::profiles::MarginSettings;
use crate::dhan::depth_slots::Capacity;
use crate::dhan::instruments::segments::ExchangeSegment;
use crate::dhan::pacing::Pacer;
use crate::dhan::spot_calls::{self, SpotCall};
use crate::market_data::snapshot::EvaluationSnapshot;
use crate::server::engine::ExecutionChannels;
use crate::server::state::{EngineState, EventKind, now_millis};
use crate::telegram::{Notice, Topic};

pub(crate) struct Launch<'parts> {
    pub(crate) state: &'parts EngineState,
    pub(crate) client_id: &'parts str,
    pub(crate) access_token: &'parts str,
    pub(crate) pacer: &'parts Pacer,
    pub(crate) channels: &'parts ExecutionChannels,
    pub(crate) snapshots: &'parts watch::Receiver<Arc<EvaluationSnapshot>>,
    pub(crate) watchlist: &'parts watch::Sender<Arc<Watched>>,
    pub(crate) depth_sockets: &'parts watch::Receiver<Capacity>,
    pub(crate) background: &'parts Handle,
    pub(crate) since: Instant,
}

async fn realised_before_today(
    state: &EngineState,
    background: &Handle,
    since_ms: i64,
) -> Option<Ledgers> {
    let today = match crate::market::ist_today() {
        Ok(today) => today,
        Err(error) => {
            report(state, format!("today's date is unreadable: {error:#}"));
            return None;
        }
    };
    let read = background
        .spawn_blocking(move || totals::realised_before_today(&today, since_ms))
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

pub(crate) struct Running {
    tasks: Vec<JoinHandle<()>>,
}

impl Drop for Running {
    fn drop(&mut self) {
        for task in &self.tasks {
            task.abort();
        }
    }
}

fn select_on_a_timer(
    parts: &Launch<'_>,
    band: ScanBand,
    pace: selection::Pace,
) -> (JoinHandle<()>, watch::Receiver<Arc<Selection>>) {
    let (published, selections) = watch::channel(Arc::new(Selection::default()));
    let observer = parts.state.clone();
    let task = tokio::spawn(selection::run_covered(
        parts.snapshots.clone(),
        parts.state.spot_desk().subscribe(),
        Selector::new(Some(band)),
        pace,
        published,
        move |summary, micros| observer.selector_ran(summary, micros),
    ));
    (task, selections)
}

fn call_for_spots(parts: &Launch<'_>, every: Duration) -> JoinHandle<()> {
    let desk = parts.state.spot_desk();
    desk.every(every);
    let observer = parts.state.clone();
    parts.background.spawn(spot_calls::run(
        SpotCall {
            client_id: parts.client_id.to_owned(),
            access_token: parts.access_token.to_owned(),
            pacer: parts.pacer.clone(),
            desk,
        },
        every,
        move |detail| {
            eprintln!("{detail}");
            observer.note(EventKind::Problem, detail);
        },
    ))
}

fn rotate_margin(
    parts: &Launch<'_>,
    config: &WatcherConfig,
    margin: &MarginSettings,
    selections: watch::Receiver<Arc<Selection>>,
    cover: watch::Sender<Duration>,
) -> JoinHandle<()> {
    let state = parts.state;
    let measuring = state.clone();
    let sweeping = state.clone();
    let failing = state.clone();
    parts.background.spawn(rotation::run(
        Rotation {
            client: reqwest::Client::new(),
            client_id: parts.client_id.to_owned(),
            access_token: parts.access_token.to_owned(),
            segment: ExchangeSegment::NseFno,
            pacer: parts.pacer.clone(),
            directions: config.directions(),
            product: config.product,
            refresh_ms: (margin.refresh_seconds > 0)
                .then(|| i64::from(margin.refresh_seconds) * 1_000),
            cover,
        },
        parts.snapshots.clone(),
        selections,
        state.margin_table(),
        Observers {
            measured: move |micros| measuring.margin_call_measured(micros),
            swept: move |micros| sweeping.margin_sweep_measured(micros),
            failed: move |detail: String| failing.margin_failed(&detail),
        },
    ))
}

fn read_funds(parts: &Launch<'_>) -> (JoinHandle<()>, watch::Receiver<Arc<FundState>>) {
    let (published, funds) = watch::channel(Arc::new(FundState::default()));
    let observer = parts.state.clone();
    let task = parts.background.spawn(funds::run(
        FundReader {
            client: reqwest::Client::new(),
            client_id: parts.client_id.to_owned(),
            access_token: parts.access_token.to_owned(),
            pacer: parts.pacer.clone(),
        },
        parts.channels.exposure.clone(),
        published,
        move |state, mode| observer.funds_reconciled(state, mode),
    ));
    (task, funds)
}

pub(crate) async fn launch(parts: &Launch<'_>) -> Option<Running> {
    let state = parts.state;
    let Some(profile) = state.active_profile().await else {
        state.watcher_unconfigured("no profile revision is active");
        println!("Box evaluation is off: no profile revision is active");
        return None;
    };
    let Some(refresh_ms) = profile.selector.refresh_ms else {
        state.watcher_unconfigured("the active profile sets no selector refresh");
        println!("Box evaluation is off: the active profile sets no selector refresh");
        return None;
    };
    if profile.execution.order_stream_tail_ms.is_none() {
        state.watcher_unconfigured("the active profile sets no order stream tail");
        println!("Box evaluation is off: the active profile sets no order stream tail");
        return None;
    }
    let revision = state.active_revision().await;
    let config = WatcherConfig::from_profile(&profile);
    let observer = state.clone();
    let watchlist = parts.watchlist.clone();
    let linger_ms = config.near.map_or(0, |near| near.linger_ms);
    let mut watched = Watchlist::default();
    let sockets = parts.depth_sockets.clone();
    let arm = config.authorising_arm();
    let heartbeat = config.heartbeat;
    let every = Duration::from_millis(refresh_ms);
    let (cover, covered) = watch::channel(Duration::ZERO);
    let (selecting, selections) = select_on_a_timer(
        parts,
        config.band,
        selection::Pace {
            every,
            cover: covered,
        },
    );
    let spotting = call_for_spots(parts, every);
    let rotating = rotate_margin(parts, &config, &profile.margin, selections.clone(), cover);
    let (reading, funds) = read_funds(parts);
    let since_ms = state.budget_since_ms().await.unwrap_or(i64::MIN);
    let exposure: watch::Receiver<Arc<Exposure>> = parts.channels.exposure.clone();
    let watcher = Watcher::new(
        config,
        profile.margin,
        state.authority(),
        exposure,
        parts.channels.commands.clone(),
    )
    .with_margin(state.margin_table().subscribe())
    .with_funds(funds)
    .with_depth_sockets(parts.depth_sockets.clone())
    .with_quotes(
        parts.channels.quoted.clone(),
        Arc::clone(&parts.channels.riding),
    )
    .accumulating(
        since_ms,
        realised_before_today(state, parts.background, since_ms).await,
    )
    .for_revision(revision);
    println!(
        "Box evaluation is on: r{} band {}, selector every {refresh_ms} ms, {} arm authorising",
        revision.map_or_else(|| "?".to_owned(), |value| value.to_string()),
        config.band.label(),
        arm.label()
    );
    let dispatch = Dispatch {
        commands: parts.channels.commands.clone(),
        execution: profile.execution,
        card: config.card,
        profile_revision: revision,
    };
    let watching = tokio::spawn(run(
        parts.snapshots.clone(),
        heartbeat,
        watcher,
        selections,
        parts.since,
        dispatch,
        move |outcome, stats, budget, committed| {
            let wanted = watched.update(
                &outcome.watch,
                now_millis(),
                linger_ms,
                watched_boxes(sockets.borrow().open),
            );
            watchlist.send_if_modified(|current| {
                if current.as_ref() == &wanted {
                    return false;
                }
                *current = Arc::new(wanted);
                true
            });
            observer.watcher_evaluated(arm, stats, outcome, budget, committed);
        },
    ));
    Some(Running {
        tasks: vec![selecting, spotting, rotating, watching, reading],
    })
}

#[cfg(test)]
#[path = "../../../tests/box_arbitrage/watcher/launch.rs"]
mod tests;
