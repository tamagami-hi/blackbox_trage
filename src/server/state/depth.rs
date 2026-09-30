use serde::Serialize;

use super::{EngineState, EventKind};
use crate::dhan::depth_slots::{
    BASE_DEPTH_SOCKETS, MAX_DEPTH_CONNECTIONS, Slots, THIRD_SOCKET_CONTRACTS, trigger_for,
};

const TEXT_KEPT: usize = 160;

#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct DepthConnectionView {
    pub(crate) open: bool,
    pub(crate) instruments: usize,
    pub(crate) connects: u64,
    pub(crate) losses: u64,
    pub(crate) last_error: Option<String>,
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
            connections: vec![DepthConnectionView::default(); MAX_DEPTH_CONNECTIONS],
        }
    }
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

    pub(crate) fn depth_connected(&self, slot: usize) {
        self.update(move |snapshot, _| {
            if let Some(connection) = snapshot.feed.depth.connections.get_mut(slot) {
                connection.open = true;
                connection.connects += 1;
            }
        });
    }

    pub(crate) fn depth_lost(&self, slot: usize, detail: String) {
        eprintln!("20-level depth connection {slot}: {detail}");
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

    pub(crate) fn depth_frame(&self, bytes: usize) {
        self.update(move |snapshot, _| {
            snapshot.feed.depth.frames += 1;
            snapshot.feed.depth.bytes += bytes as u64;
        });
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
}

#[cfg(test)]
#[path = "../../../tests/server/state/depth.rs"]
mod tests;
