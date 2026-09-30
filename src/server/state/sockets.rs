use serde::Serialize;

use super::{EngineState, EventKind};
use crate::dhan::sockets::{
    Admission, Budget, CLOSE_WAIT_MILLIS, DHAN_WEBSOCKETS, HELD_EVIDENCE, HELD_MILLIS, Slot, Socket,
};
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
    pub(crate) waits: u64,
    pub(crate) gave_way: u64,
    pub(crate) unconfirmed_closes: u64,
    pub(crate) rows: Vec<SocketRow>,
    pub(crate) giving_way: std::collections::BTreeSet<usize>,
    #[serde(skip)]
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
            gave_way: 0,
            unconfirmed_closes: 0,
            rows: Vec::new(),
            giving_way: std::collections::BTreeSet::new(),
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

pub(crate) struct GivingWay {
    state: EngineState,
    socket: Socket,
    asked: std::collections::BTreeSet<usize>,
}

impl GivingWay {
    pub(crate) fn also(&mut self, slot: usize) {
        if !self.asked.insert(slot) {
            return;
        }
        let detail = format!(
            "the 20-level depth socket in slot {slot} gives way so the {} can reconnect; its open \
             boxes' legs move to a live socket at once",
            self.socket.label()
        );
        eprintln!("{detail}");
        let slot_asked = slot;
        self.state.update(move |snapshot, now| {
            snapshot.feed.sockets.giving_way.insert(slot_asked);
            snapshot.feed.sockets.gave_way += 1;
            snapshot.record(EventKind::Feed, detail.clone(), now);
        });
        self.state.giving_way_signal.notify_one();
    }
}

impl Drop for GivingWay {
    fn drop(&mut self) {
        let asked = std::mem::take(&mut self.asked);
        if asked.is_empty() {
            return;
        }
        self.state.update(move |snapshot, _| {
            for slot in &asked {
                snapshot.feed.sockets.giving_way.remove(slot);
            }
        });
        self.state.giving_way_signal.notify_one();
    }
}

impl EngineState {
    pub(crate) fn socket_clock_ms(&self) -> i64 {
        i64::try_from(self.socket_clock.elapsed().as_millis()).unwrap_or(i64::MAX)
    }

    pub(crate) fn reserve_socket_slot(&self, socket: Socket) -> Admission {
        let at = self.socket_clock_ms();
        self.update(move |snapshot, _| {
            let admission = snapshot.feed.sockets.budget.reserve(socket, at);
            snapshot.feed.sockets.rebuilt(at);
            admission
        })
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

    pub(crate) fn socket_standing(&self, socket: Socket) -> crate::dhan::sockets::Slot {
        self.sender.borrow().feed.sockets.budget.slot_of(socket)
    }

    pub(crate) fn gives_way_for(&self, socket: Socket) -> GivingWay {
        GivingWay {
            state: self.clone(),
            socket,
            asked: std::collections::BTreeSet::new(),
        }
    }

    pub(crate) fn depth_giving_way(&self) -> std::collections::BTreeSet<usize> {
        self.sender.borrow().feed.sockets.giving_way.clone()
    }

    pub(crate) async fn wait_for_giving_way(&self) {
        self.giving_way_signal.notified().await;
    }

    pub(crate) fn socket_close_unconfirmed(&self, slot: usize) {
        let socket = Socket::Depth(slot);
        let detail = format!(
            "the {} socket did not confirm its close within {}ms, so it counts as held for {}s \
             ({HELD_EVIDENCE}) and the next depth socket gives way: Dhan's annexure says of 805 \
             that further requests may result in the user being blocked, so the engine never asks \
             for a sixth",
            socket.label(),
            CLOSE_WAIT_MILLIS,
            HELD_MILLIS / 1_000
        );
        eprintln!("{detail}");
        let at = self.socket_clock_ms();
        self.update(move |snapshot, now| {
            snapshot.feed.sockets.budget.held(socket, at);
            snapshot.feed.sockets.unconfirmed_closes += 1;
            snapshot.feed.sockets.rebuilt(at);
            snapshot.record(EventKind::Problem, detail.clone(), now);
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

    pub(crate) fn socket_waited(&self, socket: Socket, until_ms: i64) {
        let detail = format!(
            "the {} socket waits {}ms before reconnecting, so the engine never asks Dhan for a \
             sixth websocket",
            socket.label(),
            (until_ms - self.socket_clock_ms()).max(0)
        );
        eprintln!("{detail}");
        self.update(move |snapshot, now| {
            snapshot.feed.sockets.waits += 1;
            snapshot.record(EventKind::Feed, detail.clone(), now);
        });
    }

    pub(crate) fn depth_capacity(&self) -> crate::dhan::depth_slots::Capacity {
        let held = self.sender.borrow();
        let ceiling = crate::dhan::depth_slots::depth_ceiling(false, held.feed.depth.shed as usize)
            .min(held.feed.sockets.budget.depth.len());
        crate::dhan::depth_slots::Capacity { ceiling, open: 0 }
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
