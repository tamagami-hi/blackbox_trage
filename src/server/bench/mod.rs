mod frames;
mod profile;
mod synthetic;

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use futures_util::StreamExt;
use tokio::sync::{mpsc, watch};

use crate::box_arbitrage::execution::line::{CommandLine, Ticketed};
use crate::box_arbitrage::execution::orders::Exposure;
use crate::box_arbitrage::margin::table::{Entry, MarginTable, key_space};
use crate::box_arbitrage::strategy::selection::{self, Selection};
use crate::box_arbitrage::strategy::selector::{Selector, plan};
use crate::box_arbitrage::watcher::config::WatcherConfig;
use crate::box_arbitrage::watcher::cycle;
use crate::box_arbitrage::watcher::dispatch::Dispatch;
use crate::box_arbitrage::watcher::scheduler::Watcher;
use crate::common::money::Money;
use crate::control::Authority;
use crate::dhan::dhan_ws::CAPTURE_FLOOR_US;
use crate::dhan::feed_loop::FrameClock;
use crate::market_data::MarketState;
use crate::market_data::snapshot::{EvaluationSnapshot, SnapshotPublisher};
use crate::runtime::Runtimes;
use crate::server::http::tab_frames;
use crate::server::state::{EngineState, now_millis};
use synthetic::Universe;

const FRAME_EVERY: Duration = Duration::from_millis(1);
const WARM_UP: Duration = Duration::from_secs(1);
const MEASURED: Duration = Duration::from_secs(5);
const SUBSCRIBERS: [usize; 3] = [0, 1, 2];
const MARGIN_PER_LOT: Money = Money::from_rupees(40_000);
const COMMAND_CAPACITY: usize = 32;

#[derive(Default)]
struct Samples {
    publish_ns: Vec<u64>,
    scan_us: Vec<u64>,
    signal_us: Vec<u64>,
}

struct Feed {
    frames: FrameClock,
    market: MarketState,
    publisher: SnapshotPublisher,
}

struct Figures {
    frame_ns: Vec<u64>,
    samples: Samples,
    published: u64,
}

fn at_rank(sorted: &[u64], per_mille: usize) -> u64 {
    if sorted.is_empty() {
        return 0;
    }
    let rank = (per_mille * sorted.len()).div_ceil(1_000).saturating_sub(1);
    sorted[rank.min(sorted.len() - 1)]
}

fn summary(mut values: Vec<u64>, unit: &str, divisor: f64) -> String {
    values.sort_unstable();
    let shown = |value: u64| value as f64 / divisor;
    format!(
        "p50 {:.1}{unit} p99 {:.1}{unit} p99.9 {:.1}{unit} max {:.1}{unit} ({} samples)",
        shown(at_rank(&values, 500)),
        shown(at_rank(&values, 990)),
        shown(at_rank(&values, 999)),
        shown(values.last().copied().unwrap_or(0)),
        values.len()
    )
}

fn margin_table(
    snapshot: &EvaluationSnapshot,
    config: &WatcherConfig,
    universe: &Universe,
) -> MarginTable {
    let planned = plan(snapshot, &universe.spots, config.band);
    let keys = key_space(snapshot, &planned, &config.directions(), config.product);
    let band = keys.iter().map(|(key, _)| key.clone()).collect();
    keys.into_iter()
        .fold(MarginTable::default().banded(band), |table, (key, _)| {
            table.recorded(
                key,
                Entry::Measured {
                    per_lot: MARGIN_PER_LOT,
                    observed_at_ms: now_millis(),
                },
            )
        })
}

async fn acknowledge(mut queue: mpsc::Receiver<Ticketed>, exposure: watch::Sender<Arc<Exposure>>) {
    while let Some(queued) = queue.recv().await {
        exposure.send_replace(Arc::new(Exposure {
            processed: queued.ticket,
            ..Exposure::default()
        }));
    }
}

async fn drive(mut feed: Feed, state: EngineState, frames: Arc<Vec<Vec<u8>>>) -> Vec<u64> {
    let mut times = Vec::with_capacity(8_192);
    let started = tokio::time::Instant::now();
    let mut next = started;
    for frame in frames.iter().cycle() {
        next += FRAME_EVERY;
        tokio::time::sleep_until(next).await;
        let began = Instant::now();
        feed.frames
            .binary(frame, &mut feed.market, &mut feed.publisher, &state);
        let took = began.elapsed().as_nanos() as u64;
        let elapsed = started.elapsed();
        if elapsed >= WARM_UP {
            times.push(took);
        }
        if elapsed >= WARM_UP + MEASURED {
            break;
        }
    }
    times
}

fn scenario(runtimes: &Runtimes, universe: &Universe, subscribers: usize) -> Result<Figures> {
    let state = EngineState::new();
    let config = WatcherConfig::from_profile(&universe.profile);
    let since = Instant::now();
    let (mut publisher, snapshots) = SnapshotPublisher::new(CAPTURE_FLOOR_US);
    let mut feed_market = universe.market.clone();
    let mut frames = FrameClock::new(since, now_millis());
    for frame in &universe.frames[..universe.sweep] {
        frames.binary(frame, &mut feed_market, &mut publisher, &state);
    }
    std::thread::sleep(Duration::from_micros(CAPTURE_FLOOR_US));
    publisher.capture(&mut feed_market, since);
    let snapshot = Arc::clone(&snapshots.borrow());
    let (_margin, margin) = watch::channel(Arc::new(margin_table(&snapshot, &config, universe)));
    let (_authority, authority) = watch::channel(Authority {
        killed: false,
        running: true,
        entries_open: true,
        live_permitted: false,
    });
    let (exposed, exposure) = watch::channel(Arc::new(Exposure::default()));
    let (line, queue) = CommandLine::new(COMMAND_CAPACITY);
    let (selected, selections) = watch::channel(Arc::new(Selection::default()));
    let (_spots, spots) = watch::channel(Arc::new(universe.spots.clone()));

    let entered = runtimes.trading.enter();
    let observer = state.clone();
    let selecting = tokio::spawn(selection::run(
        snapshots.clone(),
        spots,
        Selector::new(Some(config.band)),
        Duration::from_millis(universe.profile.selector.refresh_ms.unwrap_or(1_000)),
        selected,
        move |summary, micros| observer.selector_ran(summary, micros),
    ));
    let acknowledging = tokio::spawn(acknowledge(queue, exposed));
    let samples = Arc::new(Mutex::new(Samples::default()));
    let recorded = Arc::clone(&samples);
    let observer = state.clone();
    let arm = config.authorising_arm();
    let watcher = Watcher::new(
        config,
        universe.profile.margin,
        authority,
        exposure,
        line.clone(),
    )
    .with_margin(margin);
    let dispatch = Dispatch {
        commands: line,
        execution: universe.profile.execution,
        card: config.card,
        profile_revision: None,
    };
    let watching = tokio::spawn(cycle::run(
        snapshots,
        config.heartbeat,
        watcher,
        selections,
        since,
        dispatch,
        move |outcome, stats, budget, committed| {
            let signalled = outcome.signalled_us.clone();
            let began = Instant::now();
            observer.watcher_evaluated(arm, stats, outcome, budget, committed);
            let took = began.elapsed().as_nanos() as u64;
            let mut samples = recorded.lock().unwrap_or_else(PoisonError::into_inner);
            samples.publish_ns.push(took);
            samples.scan_us.extend(stats.evaluation_us);
            samples.signal_us.extend_from_slice(&signalled);
        },
    ));
    drop(entered);

    let published = Arc::new(AtomicU64::new(0));
    let tabs: Vec<_> = (0..subscribers)
        .map(|_| {
            let counted = Arc::clone(&published);
            let frames = tab_frames(state.clone());
            runtimes.background.spawn(async move {
                let mut frames = std::pin::pin!(frames);
                while frames.next().await.is_some() {
                    counted.fetch_add(1, Ordering::Relaxed);
                }
            })
        })
        .collect();

    let feed = Feed {
        frames,
        market: feed_market,
        publisher,
    };
    let frames = Arc::new(universe.frames.clone());
    let frame_ns = runtimes
        .trading
        .block_on(runtimes.trading.spawn(drive(feed, state.clone(), frames)))
        .context("the frame driver did not finish")?;
    let _finished = runtimes
        .trading
        .block_on(async { tokio::time::timeout(Duration::from_secs(2), watching).await });
    selecting.abort();
    acknowledging.abort();
    for tab in &tabs {
        tab.abort();
    }
    let samples = std::mem::take(&mut *samples.lock().unwrap_or_else(PoisonError::into_inner));
    Ok(Figures {
        frame_ns,
        samples,
        published: published.load(Ordering::Relaxed),
    })
}

fn describe(universe: &Universe) -> String {
    let expiries: Vec<String> = universe
        .expiries
        .iter()
        .map(|(expiry, chains)| format!("{expiry} ({chains})"))
        .collect();
    format!(
        "telemetry bench on {}: {} chains, {} legs at ATM ±5 about each chain's middle strike, \
         nearest expiries {}; one chain in {} mispriced to qualify; {} packets a frame, a frame \
         every {} ms, {} s measured after {} s; credential-free, nothing leaves the process",
        universe.source,
        universe.chains,
        universe.legs,
        expiries.join(", "),
        frames::MISPRICED_EVERY,
        frames::PACKETS_PER_FRAME,
        FRAME_EVERY.as_millis(),
        MEASURED.as_secs(),
        WARM_UP.as_secs()
    )
}

pub(crate) fn run(master: Option<String>) -> Result<()> {
    let runtimes = crate::runtime::build()?;
    let universe = Universe::build(master.as_deref())?;
    println!("{}", describe(&universe));
    for subscribers in SUBSCRIBERS {
        let figures = scenario(&runtimes, &universe, subscribers)?;
        println!(
            "{subscribers} stream subscriber(s), {} frames published:",
            figures.published
        );
        println!(
            "  feed loop per frame     {}",
            summary(figures.frame_ns, "us", 1_000.0)
        );
        println!(
            "  watcher publish a pass  {}",
            summary(figures.samples.publish_ns, "us", 1_000.0)
        );
        println!(
            "  watcher scan            {}",
            summary(figures.samples.scan_us, "us", 1.0)
        );
        println!(
            "  tick to signal          {}",
            summary(figures.samples.signal_us, "us", 1.0)
        );
    }
    println!(
        "this machine is not the deployment target; the host's figures come from the paper day"
    );
    Ok(())
}
