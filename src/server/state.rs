use std::sync::Arc;

use serde::Serialize;
use tokio::sync::watch;

use crate::dhan_api::instruments::Catalog;

pub(crate) const VERSION: &str = env!("CARGO_PKG_VERSION");

pub(crate) const PROFILE: &str = if cfg!(debug_assertions) {
    "debug"
} else {
    "release"
};

pub(crate) const FEED_SILENCE_LIMIT_MS: u64 = 40_000;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Phase {
    Starting,
    Authenticating,
    AuthFailed,
    LoadingInstruments,
    InstrumentsFailed,
    Ready,
    FeedConnected,
    FeedDisconnected,
}

impl Phase {
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Starting => "starting",
            Self::Authenticating => "authenticating",
            Self::AuthFailed => "auth failed",
            Self::LoadingInstruments => "loading instruments",
            Self::InstrumentsFailed => "instruments failed",
            Self::Ready => "ready",
            Self::FeedConnected => "feed connected",
            Self::FeedDisconnected => "feed disconnected",
        }
    }

    pub(crate) const fn is_healthy(self) -> bool {
        matches!(self, Self::Ready | Self::FeedConnected)
    }
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct ChainView {
    pub(crate) segment: String,
    pub(crate) symbol: String,
    pub(crate) expiry: String,
    pub(crate) contracts: usize,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct CatalogView {
    pub(crate) spot_instruments: usize,
    pub(crate) spot_messages: usize,
    pub(crate) option_instruments: usize,
    pub(crate) option_messages: usize,
    pub(crate) total_instruments: usize,
    pub(crate) total_messages: usize,
    pub(crate) connections_required: usize,
    pub(crate) index_underlyings: usize,
    pub(crate) stock_underlyings: usize,
    pub(crate) spot_index: usize,
    pub(crate) spot_equity: usize,
    pub(crate) dropped: Vec<String>,
    pub(crate) chains: Vec<ChainView>,
}

impl CatalogView {
    fn from_catalog(catalog: &Catalog) -> Self {
        let report = &catalog.report;
        let chains: Vec<ChainView> = report
            .index_chains
            .iter()
            .map(|chain| ChainView {
                segment: chain.underlying.segment.as_str().to_owned(),
                symbol: chain.underlying.symbol.clone(),
                expiry: chain.expiry.clone(),
                contracts: chain.contracts,
            })
            .collect();

        Self {
            spot_instruments: catalog.spot.len(),
            spot_messages: catalog.spot.message_count(),
            option_instruments: catalog.index_options.len(),
            option_messages: catalog.index_options.message_count(),
            total_instruments: catalog.len(),
            total_messages: catalog.message_count(),
            connections_required: catalog.connections_required(),
            index_underlyings: report.index_underlyings,
            stock_underlyings: report.stock_underlyings,
            spot_index: report.spot_index,
            spot_equity: report.spot_equity,
            dropped: report
                .unresolved
                .iter()
                .map(|key| format!("{} {}", key.segment.as_str(), key.symbol))
                .collect(),
            chains,
        }
    }
}

#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct FeedView {
    pub(crate) connected: bool,
    pub(crate) connects: u64,
    pub(crate) disconnects: u64,
    pub(crate) frames: u64,
    pub(crate) bytes: u64,
    pub(crate) last_frame_at_ms: Option<i64>,
    pub(crate) subscribed: usize,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct Snapshot {
    pub(crate) version: &'static str,
    pub(crate) profile: &'static str,
    pub(crate) sequence: u64,
    pub(crate) phase: Phase,
    pub(crate) phase_label: &'static str,
    pub(crate) detail: String,
    pub(crate) started_at_ms: i64,
    pub(crate) updated_at_ms: i64,
    pub(crate) uptime_seconds: i64,
    pub(crate) as_of: Option<String>,
    pub(crate) catalog: Option<CatalogView>,
    pub(crate) feed: FeedView,
}

impl Snapshot {
    fn new(now: i64) -> Self {
        Self {
            version: VERSION,
            profile: PROFILE,
            sequence: 0,
            phase: Phase::Starting,
            phase_label: Phase::Starting.label(),
            detail: String::new(),
            started_at_ms: now,
            updated_at_ms: now,
            uptime_seconds: 0,
            as_of: None,
            catalog: None,
            feed: FeedView::default(),
        }
    }

    pub(crate) fn feed_age_ms(&self, now: i64) -> Option<u64> {
        self.feed
            .last_frame_at_ms
            .map(|at| now.saturating_sub(at).max(0) as u64)
    }
}

#[derive(Clone)]
pub(crate) struct EngineState {
    sender: Arc<watch::Sender<Snapshot>>,
}

impl EngineState {
    pub(crate) fn new() -> Self {
        let (sender, _) = watch::channel(Snapshot::new(now_millis()));
        Self {
            sender: Arc::new(sender),
        }
    }

    pub(crate) fn subscribe(&self) -> watch::Receiver<Snapshot> {
        self.sender.subscribe()
    }

    pub(crate) fn snapshot(&self) -> Snapshot {
        let mut snapshot = self.sender.borrow().clone();
        snapshot.uptime_seconds = (now_millis() - snapshot.started_at_ms) / 1_000;
        snapshot
    }

    fn update(&self, apply: impl FnOnce(&mut Snapshot)) {
        self.sender.send_modify(|snapshot| {
            apply(snapshot);
            let now = now_millis();
            snapshot.sequence += 1;
            snapshot.updated_at_ms = now;
            snapshot.uptime_seconds = (now - snapshot.started_at_ms) / 1_000;
            snapshot.phase_label = snapshot.phase.label();
        });
    }

    pub(crate) fn set_phase(&self, phase: Phase, detail: impl Into<String>) {
        self.update(|snapshot| {
            snapshot.phase = phase;
            snapshot.detail = detail.into();
        });
    }

    pub(crate) fn set_catalog(&self, as_of: &str, catalog: &Catalog) {
        let view = CatalogView::from_catalog(catalog);
        let subscribed = catalog.len();
        self.update(|snapshot| {
            snapshot.as_of = Some(as_of.to_owned());
            snapshot.catalog = Some(view);
            snapshot.feed.subscribed = subscribed;
        });
    }

    pub(crate) fn feed_connected(&self) {
        self.update(|snapshot| {
            snapshot.phase = Phase::FeedConnected;
            snapshot.detail = String::new();
            snapshot.feed.connected = true;
            snapshot.feed.connects += 1;
        });
    }

    pub(crate) fn feed_disconnected(&self, detail: impl Into<String>) {
        self.update(|snapshot| {
            snapshot.phase = Phase::FeedDisconnected;
            snapshot.detail = detail.into();
            snapshot.feed.connected = false;
            snapshot.feed.disconnects += 1;
        });
    }

    pub(crate) fn feed_frame(&self, bytes: usize) {
        self.update(|snapshot| {
            snapshot.feed.frames += 1;
            snapshot.feed.bytes += bytes as u64;
            snapshot.feed.last_frame_at_ms = Some(now_millis());
        });
    }
}

pub(crate) fn now_millis() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_millis() as i64)
}
