use serde::Serialize;

use super::{EngineState, EventKind};
use crate::dhan::sockets::{Budget, DHAN_WEBSOCKETS, HELD_EVIDENCE, HELD_MILLIS, Slot, Socket};
use crate::server::engine::session::Session;

#[derive(Clone, Debug, Serialize)]
pub(crate) struct SocketRow {
    pub(crate) socket: String,
    pub(crate) standing: &'static str,
    pub(crate) held_ms_left: Option<i64>,
    pub(crate) counts: usize,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct SocketBudgetView {
    pub(crate) ceiling: usize,
    pub(crate) counted: usize,
    pub(crate) held_millis: i64,
    pub(crate) held_evidence: &'static str,
    pub(crate) rows: Vec<SocketRow>,
    #[serde(skip)]
    budget: Budget,
}

impl SocketBudgetView {
    fn rebuilt(&mut self, now_ms: i64) {
        let budget = &self.budget;
        let mut rows = Vec::with_capacity(DHAN_WEBSOCKETS);
        let mut push = |socket: Socket, slot: Slot| {
            rows.push(SocketRow {
                socket: socket.label().to_owned(),
                standing: slot.standing.label(),
                held_ms_left: slot.stale_until(now_ms).map(|until| until - now_ms),
                counts: slot.counts_at(now_ms),
            });
        };
        push(Socket::MainFeed, budget.main_feed);
        push(Socket::OrderUpdate, budget.order_update);
        self.counted = budget.counted(now_ms);
        self.rows = rows;
    }
}

impl Default for SocketBudgetView {
    fn default() -> Self {
        let mut view = Self {
            ceiling: DHAN_WEBSOCKETS,
            counted: 0,
            held_millis: HELD_MILLIS,
            held_evidence: HELD_EVIDENCE,
            rows: Vec::new(),
            budget: Budget::default(),
        };
        view.rebuilt(0);
        view
    }
}

impl EngineState {
    pub(crate) fn socket_clock_ms(&self) -> i64 {
        i64::try_from(self.socket_clock.elapsed().as_millis()).unwrap_or(i64::MAX)
    }

    pub(crate) fn reserve_socket_slot(&self, socket: Socket) {
        let at = self.socket_clock_ms();
        self.update(move |snapshot, _| {
            snapshot.feed.sockets.budget.reserve(socket);
            snapshot.feed.sockets.rebuilt(at);
        });
    }

    pub(crate) fn socket_opened(&self, socket: Socket) {
        let at = self.socket_clock_ms();
        self.update(move |snapshot, _| {
            snapshot.feed.sockets.budget.opened(socket);
            snapshot.feed.sockets.rebuilt(at);
        });
    }

    pub(crate) fn socket_closed_cleanly(&self, socket: Socket) {
        let at = self.socket_clock_ms();
        self.update(move |snapshot, _| {
            snapshot.feed.sockets.budget.closed_cleanly(socket);
            snapshot.feed.sockets.rebuilt(at);
        });
    }

    pub(crate) fn socket_disconnected_by_dhan(&self, socket: Socket, code: i16) {
        let detail = format!(
            "Dhan disconnected the {} socket with code {code}, which frees its slot at once, so \
             nothing waits out the {}s window",
            socket.label(),
            HELD_MILLIS / 1_000
        );
        eprintln!("{detail}");
        let at = self.socket_clock_ms();
        self.update(move |snapshot, now| {
            snapshot.feed.sockets.budget.closed_cleanly(socket);
            snapshot.feed.sockets.rebuilt(at);
            snapshot.record(EventKind::Feed, detail.clone(), now);
        });
    }

    pub(crate) fn socket_held(&self, socket: Socket, detail: &str) {
        let detail = detail.to_owned();
        let at = self.socket_clock_ms();
        self.update(move |snapshot, now| {
            let windowed = snapshot.feed.sockets.budget.held(socket, at);
            snapshot.feed.sockets.rebuilt(at);
            let text = if windowed {
                format!(
                    "the {} socket was lost without a clean close, so it counts against Dhan's \
                     {DHAN_WEBSOCKETS} for {}s ({HELD_EVIDENCE}): {detail}",
                    socket.label(),
                    HELD_MILLIS / 1_000
                )
            } else {
                format!(
                    "the {} socket never opened, so no slot is held against Dhan's \
                     {DHAN_WEBSOCKETS}: {detail}",
                    socket.label()
                )
            };
            snapshot.record(EventKind::Feed, text, now);
        });
    }

    pub(crate) fn sessions(&self) -> tokio::sync::watch::Receiver<Option<Session>> {
        self.order_updates.subscribe()
    }

    pub(crate) fn order_stream_tail(&self) -> tokio::sync::watch::Receiver<std::time::Duration> {
        self.order_tail.subscribe()
    }

    pub(crate) async fn refresh_order_stream_tail(&self) {
        let tail = self
            .active_profile()
            .await
            .and_then(|profile| profile.execution.order_stream_tail_ms)
            .map_or(std::time::Duration::ZERO, std::time::Duration::from_millis);
        self.set_order_stream_tail(tail);
    }

    pub(crate) fn set_order_stream_tail(&self, tail: std::time::Duration) {
        self.order_tail.send_if_modified(|current| {
            if *current == tail {
                return false;
            }
            *current = tail;
            true
        });
    }

    pub(crate) fn publish_session(&self, session: Option<Session>) {
        self.order_updates.send_if_modified(|current| {
            match (current.as_ref(), session.as_ref()) {
                (None, None) => return false,
                (Some(held), Some(next)) if held.opens_the_same_sockets(next) => return false,
                _ => {}
            }
            *current = session;
            true
        });
    }
}

#[cfg(test)]
#[path = "../../../tests/server/state/sockets.rs"]
mod tests;
