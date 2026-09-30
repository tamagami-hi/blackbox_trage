use crate::box_arbitrage::strategy::selector::SelectorSummary;
use crate::dhan::instruments::MAX_PER_CONNECTION;
use crate::market_data::Coverage;

use super::views::{EventKind, MarketDataView, Phase, PostbackOutcome};
use super::{EngineState, Snapshot, now_millis, truncate};

fn recovered(snapshot: &mut Snapshot, at: i64) {
    let Some(lost_at) = snapshot.feed.lost_at_ms.take() else {
        return;
    };
    let took = at.saturating_sub(lost_at).max(0);
    snapshot.feed.recoveries += 1;
    snapshot.feed.last_recovery_ms = Some(took);
    snapshot.feed.slowest_recovery_ms =
        Some(snapshot.feed.slowest_recovery_ms.unwrap_or(0).max(took));
    snapshot.record(
        EventKind::Feed,
        format!(
            "the main feed recovered {took}ms after it was lost, counted to the first frame on \
             the new connection"
        ),
        at,
    );
}

impl EngineState {
    pub(crate) fn feed_connected(&self) {
        self.update(|snapshot, now| {
            snapshot.phase = Phase::FeedConnected;
            snapshot.detail = String::new();
            snapshot.feed.connected = true;
            snapshot.feed.connects += 1;
            snapshot.feed.retrying = false;
            snapshot.record(EventKind::Feed, "feed connected", now);
        });
    }

    pub(crate) fn feed_recovering(&self) {
        self.update(|snapshot, _| snapshot.feed.retrying = true);
    }

    pub(crate) fn feed_stopped(&self, detail: &str) {
        let detail = truncate(detail);
        self.update(move |snapshot, now| {
            snapshot.phase = Phase::FeedDisconnected;
            snapshot.detail = detail.clone();
            snapshot.feed.connected = false;
            snapshot.feed.retrying = false;
            snapshot.record(EventKind::Problem, detail.clone(), now);
        });
    }

    pub(crate) fn feed_not_started(&self, detail: impl Into<String>) {
        let detail = truncate(&detail.into());
        self.update(move |snapshot, now| {
            snapshot.phase = Phase::FeedDisconnected;
            snapshot.detail = detail.clone();
            snapshot.feed.connected = false;
            snapshot.feed.subscribed = 0;
            snapshot.limits.clear_universe();
            snapshot.record(EventKind::Feed, format!("feed not started: {detail}"), now);
        });
    }

    pub(crate) fn feed_disconnected(&self, detail: impl Into<String>) {
        let detail = truncate(&detail.into());
        self.update(move |snapshot, now| {
            snapshot.phase = Phase::FeedDisconnected;
            snapshot.detail = detail.clone();
            snapshot.feed.connected = false;
            snapshot.feed.disconnects += 1;
            snapshot.feed.subscribed = 0;
            snapshot.feed.lost_at_ms = Some(now);
            snapshot.limits.clear_universe();
            snapshot.record(EventKind::Feed, format!("feed disconnected: {detail}"), now);
        });
        self.wire.feed.lost();
    }

    pub(crate) fn feed_frame(
        &self,
        bytes: usize,
        coverage: Coverage,
        sweeps: &[u64],
        frame_gap_us: Option<u64>,
        origin_ms: i64,
    ) {
        let latency = &self.wire.latency;
        if let Some(gap) = frame_gap_us {
            latency.record_frame_interval(gap);
        }
        for sweep in sweeps {
            latency.record_sweep_interval(*sweep);
        }
        let at = now_millis();
        self.wire.feed.frame(bytes, at, origin_ms, &coverage);
        if self.wire.feed.recovered() {
            self.defer(move |snapshot| recovered(snapshot, at));
        }
    }

    pub(crate) fn feed_snapshot(&self, sequence: u64) {
        self.wire.feed.captured(sequence);
    }

    pub(crate) fn margin_call_measured(&self, micros: u64) {
        self.wire.latency.record_margin_call(micros);
    }

    pub(crate) fn quote_call_measured(&self, micros: u64, riding: bool) {
        self.wire.latency.record_quote_call(micros, riding);
    }

    pub(crate) fn margin_failed(&self, detail: &str) {
        let detail = super::truncate(detail);
        self.update(move |snapshot, _| snapshot.margin_failure = Some(detail.clone()));
    }

    pub(crate) fn selector_ran(&self, selector: SelectorSummary, micros: u64) {
        self.wire.latency.record_selector_pass(micros);
        self.wire.selector.send_replace(selector);
        self.wire.selected();
    }

    pub(crate) fn margin_sweep_measured(&self, micros: u64) {
        self.wire.latency.record_margin_sweep(micros);
    }

    pub(crate) fn feed_subscribed(&self, instruments: usize, messages: usize, largest: usize) {
        self.update(move |snapshot, _| {
            snapshot.feed.subscribed = instruments;
            snapshot.feed.market_data.messages_sent = messages;
            snapshot
                .limits
                .set_universe(instruments as u64, largest as u64);
        });
    }

    pub(crate) fn feed_generation(&self, generation: u32, coverage: Coverage, origin_ms: i64) {
        self.wire.feed.connected(origin_ms, &coverage);
        self.update(move |snapshot, _| {
            snapshot.feed.market_data = MarketDataView {
                generation,
                ..MarketDataView::default()
            };
            snapshot.feed.subscribed = 0;
            snapshot.limits.clear_universe();
        });
    }

    pub(crate) fn record_consent(&self) {
        self.update(|snapshot, now| snapshot.limits.record_consent(now / 1_000));
    }

    pub(crate) fn record_rest_call(&self) {
        self.update(|snapshot, now| snapshot.limits.record_rest_call(now / 1_000));
    }

    pub(crate) fn record_quote_call(&self) {
        self.update(|snapshot, now| snapshot.limits.record_quote_call(now / 1_000));
    }

    pub(crate) fn set_option_universe(
        &self,
        legs: usize,
        total: usize,
        messages: usize,
        strikes_per_side: usize,
    ) {
        self.update(move |snapshot, _| {
            if let Some(catalog) = snapshot.catalog.as_mut() {
                catalog.strikes_per_side = strikes_per_side;
                catalog.band_subscribed = legs;
                catalog.planned_total = total;
                catalog.planned_messages = messages;
                catalog.planned_connections = total.div_ceil(MAX_PER_CONNECTION);
                catalog.planned_spare = MAX_PER_CONNECTION.saturating_sub(total);
            }
        });
    }

    pub(crate) fn consents_used(&self) -> u64 {
        self.sender.borrow().limits.consents()
    }

    pub(crate) fn postback(&self, outcome: PostbackOutcome, bytes: usize) {
        self.update(move |snapshot, now| {
            match outcome {
                PostbackOutcome::Stored => snapshot.feed.postbacks_stored += 1,
                PostbackOutcome::Oversized => snapshot.feed.postbacks_rejected += 1,
                PostbackOutcome::Unwritable => snapshot.feed.postbacks_failed += 1,
            }
            let kind = match outcome {
                PostbackOutcome::Stored => EventKind::Postback,
                _ => EventKind::Problem,
            };
            snapshot.record(
                kind,
                format!("postback {}, {bytes} bytes", outcome.label()),
                now,
            );
        });
    }
}

#[cfg(test)]
#[path = "../../../tests/server/state/telemetry.rs"]
mod tests;
