use crate::box_arbitrage::universe::Catalog;
use crate::pipeline::{Stage, Status};

use std::sync::atomic::Ordering;

use super::views::{CachedToken, CatalogView, EventKind, FeedView, Phase, TokenRequest};
use super::{EngineState, truncate};

impl EngineState {
    pub(crate) fn request_token(&self, request: TokenRequest) {
        self.token_request.store(request.code(), Ordering::SeqCst);
        self.note(
            EventKind::Token,
            match request {
                TokenRequest::Cached => "a start from the cached token was requested",
                TokenRequest::Fetch => "a token fetch was requested",
            },
        );
        self.token_signal.notify_one();
    }

    pub(crate) async fn wait_for_token_request(&self) {
        self.token_signal.notified().await;
    }

    pub(crate) fn take_token_request(&self) -> Option<TokenRequest> {
        TokenRequest::from_code(self.token_request.swap(0, Ordering::SeqCst))
    }

    pub(crate) fn set_catalog(&self, as_of: &str, catalog: &Catalog) {
        let view = CatalogView::from_catalog(catalog);
        let spots = catalog.spot.len();
        let ladders = catalog.report.band_chains;
        let as_of = as_of.to_owned();
        self.update(move |snapshot, now| {
            snapshot.record(
                EventKind::Catalog,
                format!("{spots} spots over {ladders} ladders for {as_of}"),
                now,
            );
            snapshot.as_of = Some(as_of);
            snapshot.catalog = Some(view);
        });
    }

    pub(crate) fn token_wait(&self, remaining: Option<String>) {
        self.update(move |snapshot, _| snapshot.token.waiting_for_fetch = remaining);
    }

    pub(crate) fn token_cached(&self, cached: Option<CachedToken>) {
        self.update(move |snapshot, _| snapshot.token.cached = cached);
    }

    pub(crate) fn token_fetching(&self) {
        self.update(|snapshot, now| {
            snapshot.token.pending = true;
            snapshot.token.requested_at_ms = Some(now);
            snapshot.token.attempts += 1;
            snapshot.token.last_error = None;
        });
    }

    pub(crate) fn token_fetched(&self) {
        self.update(|snapshot, now| {
            snapshot.token.pending = false;
            snapshot.token.completed_at_ms = Some(now);
            snapshot.token.last_error = None;
            snapshot.token.stopped = None;
            snapshot.record(EventKind::Token, "token fetched", now);
        });
    }

    pub(crate) fn token_failed(&self, detail: impl Into<String>, stopped: Option<String>) {
        let detail = truncate(&detail.into());
        self.update(move |snapshot, now| {
            snapshot.token.pending = false;
            snapshot.token.failures += 1;
            snapshot.token.last_error = Some(detail.clone());
            snapshot.token.stopped = stopped;
            snapshot.record(
                EventKind::Problem,
                format!("token fetch failed: {detail}"),
                now,
            );
        });
    }

    pub(crate) fn stage_begin(&self, stage: Stage) {
        self.update(move |snapshot, now| {
            snapshot.pipeline.begin(stage, now);
            snapshot.record(EventKind::Phase, format!("{} started", stage.label()), now);
        });
    }

    pub(crate) fn stage_done(&self, stage: Stage, detail: impl Into<String>) {
        let detail = truncate(&detail.into());
        self.update(move |snapshot, now| {
            let already = snapshot.pipeline.status_of(stage) == Status::Done;
            snapshot.pipeline.finish(stage, detail.clone(), now);
            if !already {
                snapshot.record(EventKind::Phase, format!("{} complete", stage.label()), now);
            }
        });
    }

    pub(crate) fn stage_failed(&self, stage: Stage, detail: impl Into<String>) {
        let detail = truncate(&detail.into());
        self.update(move |snapshot, now| {
            snapshot.pipeline.fail(stage, detail.clone(), now);
            snapshot.record(
                EventKind::Problem,
                format!("{} failed: {detail}", stage.label()),
                now,
            );
        });
    }

    pub(crate) fn stage_progress(&self, stage: Stage, detail: impl Into<String>) {
        let detail = truncate(&detail.into());
        self.update(move |snapshot, _| snapshot.pipeline.progress(stage, detail.clone()));
    }

    pub(crate) fn stage_blocked(&self, stage: Stage, detail: impl Into<String>) {
        let detail = truncate(&detail.into());
        self.update(move |snapshot, _| snapshot.pipeline.block(stage, detail.clone()));
    }

    pub(crate) fn stage_hold(&self, stage: Stage, detail: impl Into<String>) {
        let detail = truncate(&detail.into());
        self.update(move |snapshot, _| snapshot.pipeline.hold(stage, detail.clone()));
    }

    pub(crate) fn session_reset(&self, day: &str) {
        let day = day.to_owned();
        self.reset_built();
        self.wire.feed.reset();
        self.wire.latency.clear();
        self.margin_table.send_replace(std::sync::Arc::default());
        self.update(move |snapshot, now| {
            snapshot.phase = Phase::Reset;
            snapshot.detail =
                format!("end of day {day}; feed released, universe cleared, resources freed");
            snapshot.as_of = None;
            snapshot.catalog = None;
            snapshot.feed = FeedView::default();
            snapshot.limits.clear_universe();
            snapshot.pipeline.reset();
            snapshot.token.waiting_for_fetch = None;
            snapshot.record(
                EventKind::Phase,
                format!("end-of-day reset for {day}: resources freed"),
                now,
            );
        });
    }
}
