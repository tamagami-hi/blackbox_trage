use serde::Serialize;

use super::{EngineState, EventKind, now_millis};
use crate::dhan::sockets::{
    Admission, Budget, DHAN_WEBSOCKETS, HELD_EVIDENCE, HELD_MILLIS, Slot, Socket,
};
use crate::server::engine::order_updates::Session as OrderUpdateSession;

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
    pub(crate) waits: u64,
    pub(crate) rows: Vec<SocketRow>,
    budget: Budget,
}

impl SocketBudgetView {
    fn rebuilt(&mut self, now_ms: i64) {
        let budget = &self.budget;
        let mut rows = Vec::with_capacity(DHAN_WEBSOCKETS);
        let mut push = |socket: Socket, slot: Slot| {
            rows.push(SocketRow {
                socket: socket.label(),
                standing: slot.standing.label(),
                held_ms_left: slot.stale_until(now_ms).map(|until| until - now_ms),
                counts: slot.counts_at(now_ms),
            });
        };
        push(Socket::MainFeed, budget.main_feed);
        for (slot, standing) in budget.depth.iter().enumerate() {
            push(Socket::Depth(slot), *standing);
        }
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
            waits: 0,
            rows: Vec::new(),
            budget: Budget::default(),
        };
        view.rebuilt(0);
        view
    }
}

pub(crate) struct ClosedOnDrop {
    state: EngineState,
    socket: Socket,
}

impl Drop for ClosedOnDrop {
    fn drop(&mut self) {
        self.state.socket_closed_cleanly(self.socket);
    }
}

impl EngineState {
    pub(crate) fn socket_admits(&self, socket: Socket) -> Admission {
        self.update(move |snapshot, now| {
            let admission = snapshot.feed.sockets.budget.reserve(socket, now);
            snapshot.feed.sockets.rebuilt(now);
            admission
        })
    }

    pub(crate) fn socket_opened(&self, socket: Socket) {
        self.update(move |snapshot, now| {
            snapshot.feed.sockets.budget.opened(socket);
            snapshot.feed.sockets.rebuilt(now);
        });
    }

    pub(crate) fn socket_closed_cleanly(&self, socket: Socket) {
        self.update(move |snapshot, now| {
            snapshot.feed.sockets.budget.closed_cleanly(socket);
            snapshot.feed.sockets.rebuilt(now);
        });
    }

    pub(crate) fn socket_closes_on_drop(&self, socket: Socket) -> ClosedOnDrop {
        ClosedOnDrop {
            state: self.clone(),
            socket,
        }
    }

    pub(crate) fn socket_disconnected_by_dhan(&self, socket: Socket, code: i16) {
        let detail = format!(
            "Dhan disconnected the {} socket with code {code}, which frees its slot at once, so \
             nothing waits out the {}s window",
            socket.label(),
            HELD_MILLIS / 1_000
        );
        eprintln!("{detail}");
        self.update(move |snapshot, now| {
            snapshot.feed.sockets.budget.closed_cleanly(socket);
            snapshot.feed.sockets.rebuilt(now);
            snapshot.record(EventKind::Feed, detail.clone(), now);
        });
    }

    pub(crate) fn socket_held(&self, socket: Socket, detail: &str) {
        let detail = detail.to_owned();
        self.update(move |snapshot, now| {
            let windowed = snapshot.feed.sockets.budget.held(socket, now);
            snapshot.feed.sockets.rebuilt(now);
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

    pub(crate) fn socket_waited(&self, socket: Socket, until_ms: i64) {
        let detail = format!(
            "the {} socket waits {}ms before reconnecting, so the engine never asks Dhan for a \
             sixth websocket",
            socket.label(),
            (until_ms - now_millis()).max(0)
        );
        eprintln!("{detail}");
        self.update(move |snapshot, now| {
            snapshot.feed.sockets.waits += 1;
            snapshot.record(EventKind::Feed, detail.clone(), now);
        });
    }

    pub(crate) fn depth_sockets_in_force(&self) -> usize {
        let held = self.sender.borrow();
        held.feed
            .depth
            .limit
            .min(held.feed.sockets.budget.depth.len())
    }

    pub(crate) fn order_update_sessions(
        &self,
    ) -> tokio::sync::watch::Receiver<Option<OrderUpdateSession>> {
        self.order_updates.subscribe()
    }

    pub(crate) async fn order_stream_tail(&self) -> std::time::Duration {
        self.active_profile()
            .await
            .and_then(|profile| profile.execution.order_stream_tail_ms)
            .map_or(std::time::Duration::ZERO, std::time::Duration::from_millis)
    }

    pub(crate) async fn refresh_order_stream_tail(&self) {
        let tail = self.order_stream_tail().await;
        self.order_updates.send_if_modified(|current| {
            let Some(held) = current.as_mut() else {
                return false;
            };
            if held.tail == tail {
                return false;
            }
            held.tail = tail;
            true
        });
    }

    pub(crate) fn publish_order_update_session(&self, session: Option<OrderUpdateSession>) {
        self.order_updates.send_if_modified(|current| {
            match (current.as_ref(), session.as_ref()) {
                (None, None) => return false,
                (Some(held), Some(next)) if held.serves_the_same(next) => return false,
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
