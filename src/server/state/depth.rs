use std::sync::Arc;
use std::time::Instant;

use serde::Serialize;
use tokio::sync::watch;

use super::depth_cells::{DepthFrame, DepthLatencyView};
use super::trust::{AtQuoteView, RealTimeView};
use super::views::FeedView;
use super::{EngineState, EventKind, FEED_SILENCE_LIMIT_MS, now_millis};
use crate::dhan::depth_slots::{
    BASE_DEPTH_SOCKETS, MAX_DEPTH_CONNECTIONS, Slots, THIRD_SOCKET_CONTRACTS, trigger_for,
};
use crate::market_data::snapshot::EvaluationSnapshot;
use crate::market_data::state::DeepApplied;

const TEXT_KEPT: usize = 160;

#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct DepthConnectionView {
    pub(crate) open: bool,
    pub(crate) instruments: usize,
    pub(crate) connects: u64,
    pub(crate) losses: u64,
    pub(crate) last_error: Option<String>,
    pub(crate) frames: u64,
    pub(crate) bytes: u64,
    pub(crate) frame_age_ms: Option<u64>,
    pub(crate) quiet: bool,
    pub(crate) updates_last_second: u64,
    pub(crate) last_recovery_ms: Option<i64>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct DepthFeedView {
    pub(crate) ceiling: usize,
    pub(crate) sockets: usize,
    pub(crate) base_sockets: usize,
    pub(crate) next_socket_at: usize,
    pub(crate) max_connections: usize,
    pub(crate) wanted: usize,
    pub(crate) placed: usize,
    pub(crate) frames: u64,
    pub(crate) bytes: u64,
    pub(crate) shed: u64,
    pub(crate) last_shed_code: Option<i16>,
    pub(crate) last_text: Option<String>,
    pub(crate) updates_last_second: u64,
    pub(crate) contracts_updated_last_second: u64,
    pub(crate) books_live: usize,
    pub(crate) books_waiting: usize,
    pub(crate) oldest_book_age_ms: Option<u64>,
    pub(crate) last_recovery_ms: Option<i64>,
    pub(crate) latency: DepthLatencyView,
    pub(crate) real_time: RealTimeView,
    pub(crate) at_quote: AtQuoteView,
    pub(crate) connections: Vec<DepthConnectionView>,
}

impl Default for DepthFeedView {
    fn default() -> Self {
        Self {
            ceiling: MAX_DEPTH_CONNECTIONS,
            sockets: 0,
            base_sockets: BASE_DEPTH_SOCKETS,
            next_socket_at: THIRD_SOCKET_CONTRACTS,
            max_connections: MAX_DEPTH_CONNECTIONS,
            wanted: 0,
            placed: 0,
            frames: 0,
            bytes: 0,
            shed: 0,
            last_shed_code: None,
            last_text: None,
            updates_last_second: 0,
            contracts_updated_last_second: 0,
            books_live: 0,
            books_waiting: 0,
            oldest_book_age_ms: None,
            last_recovery_ms: None,
            latency: DepthLatencyView::default(),
            real_time: RealTimeView::default(),
            at_quote: AtQuoteView::default(),
            connections: vec![DepthConnectionView::default(); MAX_DEPTH_CONNECTIONS],
        }
    }
}

fn age(now_ms: i64, at_ms: i64) -> u64 {
    now_ms.saturating_sub(at_ms).max(0) as u64
}

impl EngineState {
    pub(crate) fn depth_shed_count(&self) -> usize {
        self.sender.borrow().feed.depth.shed as usize
    }

    pub(crate) fn depth_planned(&self, wanted: usize, slots: &Slots, ceiling: usize) {
        let sizes: Vec<usize> = slots.iter().map(std::collections::BTreeSet::len).collect();
        let sockets = sizes.len();
        self.update(move |snapshot, _| {
            let depth = &mut snapshot.feed.depth;
            depth.wanted = wanted;
            depth.placed = sizes.iter().sum();
            depth.ceiling = ceiling;
            depth.sockets = sockets;
            depth.next_socket_at = trigger_for(sockets.max(BASE_DEPTH_SOCKETS));
            for (at, connection) in depth.connections.iter_mut().enumerate() {
                connection.instruments = sizes.get(at).copied().unwrap_or(0);
            }
        });
    }

    pub(crate) fn depth_connected(&self, slot: usize, took_us: u64, carrying: bool) {
        if let Some(cells) = self.wire.depth.slot(slot) {
            cells.connected(took_us, now_millis(), carrying);
        }
        self.update(move |snapshot, _| {
            if let Some(connection) = snapshot.feed.depth.connections.get_mut(slot) {
                connection.open = true;
                connection.connects += 1;
            }
        });
    }

    pub(crate) fn depth_idle(&self, slot: usize) {
        if let Some(cells) = self.wire.depth.slot(slot) {
            cells.idle();
        }
    }

    pub(crate) fn depth_lost(&self, slot: usize, detail: String) {
        eprintln!("20-level depth connection {slot}: {detail}");
        if let Some(cells) = self.wire.depth.slot(slot) {
            cells.lost(now_millis());
        }
        self.update(move |snapshot, now| {
            if let Some(connection) = snapshot.feed.depth.connections.get_mut(slot) {
                connection.open = false;
                connection.losses += 1;
                connection.last_error = Some(detail.clone());
            }
            snapshot.record(
                EventKind::Feed,
                format!("20-level depth connection {slot} lost: {detail}"),
                now,
            );
        });
    }

    pub(crate) fn depth_frame(&self, slot: usize, frame: &DepthFrame) {
        if let Some(cells) = self.wire.depth.slot(slot) {
            cells.frame(frame);
        }
    }

    pub(crate) fn depth_applied(&self, applied: &DeepApplied, apply_us: u64, second: i64) {
        self.wire
            .depth
            .applied(applied.fresh, &applied.first_books, apply_us, second);
    }

    pub(crate) fn follow_snapshots(
        &self,
        snapshots: watch::Receiver<Arc<EvaluationSnapshot>>,
        since: Instant,
    ) {
        self.wire.depth.follow(snapshots, since);
    }

    pub(crate) fn depth_shed(&self, code: i16) {
        let detail = format!(
            "Dhan refused a websocket with code {code}: too many connections. One 20-level depth \
             connection is given up for the rest of the session, so the main feed is not the one \
             dropped again"
        );
        eprintln!("{detail}");
        self.update(move |snapshot, now| {
            let depth = &mut snapshot.feed.depth;
            depth.shed += 1;
            depth.ceiling = depth.ceiling.saturating_sub(1);
            depth.last_shed_code = Some(code);
            snapshot.record(EventKind::Problem, detail.clone(), now);
        });
    }

    pub(crate) fn depth_text(&self, text: &str) {
        let kept: String = text.chars().take(TEXT_KEPT).collect();
        println!("20-level depth text message: {kept}");
        self.update(move |snapshot, _| {
            snapshot.feed.depth.last_text = Some(kept.clone());
        });
    }

    pub(super) fn depth_into(&self, feed: &mut FeedView, now_ms: i64) {
        let cells = &self.wire.depth;
        let second = now_ms.div_euclid(1_000);
        let depth = &mut feed.depth;
        depth.frames = cells.frames();
        depth.bytes = cells.bytes();
        depth.updates_last_second = 0;
        let mut latest = None;
        for (connection, slot) in depth.connections.iter_mut().zip(cells.slots()) {
            connection.frames = slot.frames();
            connection.bytes = slot.bytes();
            connection.frame_age_ms = slot.last_frame_at_ms().map(|at| age(now_ms, at));
            connection.quiet = connection.open
                && connection.instruments > 0
                && slot
                    .heard_at_ms()
                    .is_some_and(|at| age(now_ms, at) > FEED_SILENCE_LIMIT_MS);
            connection.updates_last_second = slot.updates_last_second(second);
            depth.updates_last_second += connection.updates_last_second;
            let recovery = slot.recovery();
            connection.last_recovery_ms = recovery.map(|(_, took)| took);
            latest = latest.max(recovery);
        }
        depth.last_recovery_ms = latest.map(|(_, took)| took);
        depth.contracts_updated_last_second = cells.contracts_updated_last_second(second);
        let books = cells.books();
        depth.books_live = books.live;
        depth.oldest_book_age_ms = books.oldest_age_ms;
        depth.books_waiting = feed.market_data.deep_books.saturating_sub(books.live);
        depth.latency = cells.latency();
        depth.real_time = self
            .wire
            .touches
            .view(second, self.wire.feed.coverage().deep_compared);
        depth.at_quote = self.wire.agreement.view();
    }
}

#[cfg(test)]
#[path = "../../../tests/server/state/depth.rs"]
mod tests;
