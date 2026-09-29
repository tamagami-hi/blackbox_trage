use serde::Serialize;

use super::{EngineState, EventKind, now_millis};
use crate::dhan::sockets::{
    Admission, Budget, DHAN_WEBSOCKETS, HELD_EVIDENCE, HELD_MILLIS, Socket, Standing,
};

#[derive(Clone, Debug, Serialize)]
pub(crate) struct SocketRow {
    pub(crate) socket: String,
    pub(crate) standing: &'static str,
    pub(crate) held_ms_left: Option<i64>,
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

fn label(standing: Standing, now_ms: i64) -> &'static str {
    match standing {
        Standing::Closed => "closed",
        Standing::Open => "open",
        Standing::Held { .. } if standing.counts_at(now_ms) => "held",
        Standing::Held { .. } => "closed",
    }
}

impl SocketBudgetView {
    fn rebuilt(&mut self, now_ms: i64) {
        let budget = &self.budget;
        let mut rows = Vec::with_capacity(DHAN_WEBSOCKETS);
        let mut push = |socket: Socket, standing: Standing| {
            rows.push(SocketRow {
                socket: socket.label(),
                standing: label(standing, now_ms),
                held_ms_left: standing.held_until(now_ms).map(|until| until - now_ms),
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

impl EngineState {
    pub(crate) fn socket_admits(&self, socket: Socket) -> Admission {
        let now_ms = now_millis();
        self.sender
            .borrow()
            .feed
            .sockets
            .budget
            .admits(socket, now_ms)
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

    pub(crate) fn socket_held(&self, socket: Socket, detail: &str) {
        let detail = detail.to_owned();
        self.update(move |snapshot, now| {
            snapshot.feed.sockets.budget.held(socket, now);
            snapshot.feed.sockets.rebuilt(now);
            snapshot.record(
                EventKind::Feed,
                format!(
                    "the {} socket was lost without a clean close, so it counts against Dhan's \
                     {DHAN_WEBSOCKETS} for {}s ({HELD_EVIDENCE}): {detail}",
                    socket.label(),
                    HELD_MILLIS / 1_000
                ),
                now,
            );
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
}

#[cfg(test)]
#[path = "../../../tests/server/state/sockets.rs"]
mod tests;
