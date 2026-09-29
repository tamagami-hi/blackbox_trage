use serde::Serialize;

use super::depth_slots::MAX_DEPTH_CONNECTIONS;

pub(crate) const DHAN_WEBSOCKETS: usize = 5;
pub(crate) const HELD_MILLIS: i64 = 40_000;
pub(crate) const HELD_EVIDENCE: &str = "dhan-ping-timeout-40s-documented-unverified";
pub(crate) const CLOSE_WAIT_MILLIS: i64 = 2_000;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Socket {
    MainFeed,
    Depth(usize),
    OrderUpdate,
}

impl Socket {
    pub(crate) const fn waits_on_a_window(self) -> bool {
        matches!(self, Self::Depth(_))
    }

    pub(crate) fn label(self) -> String {
        match self {
            Self::MainFeed => "main feed".to_owned(),
            Self::Depth(slot) => format!("20-level depth {slot}"),
            Self::OrderUpdate => "order update".to_owned(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Standing {
    #[default]
    Closed,
    Connecting,
    Open,
}

impl Standing {
    pub(crate) const fn counts(self) -> bool {
        !matches!(self, Self::Closed)
    }

    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Closed => "closed",
            Self::Connecting => "connecting",
            Self::Open => "open",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize)]
pub(crate) struct Slot {
    pub(crate) standing: Standing,
    pub(crate) stale_until_ms: Option<i64>,
}

impl Slot {
    pub(crate) fn stale_until(self, now_ms: i64) -> Option<i64> {
        self.stale_until_ms.filter(|until_ms| now_ms < *until_ms)
    }

    pub(crate) fn counts_at(self, now_ms: i64) -> usize {
        usize::from(self.standing.counts()) + usize::from(self.stale_until(now_ms).is_some())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Admission {
    Open,
    Wait { until_ms: i64 },
    CloseDepthFirst { slot: usize },
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct Budget {
    pub(crate) main_feed: Slot,
    pub(crate) depth: Vec<Slot>,
    pub(crate) order_update: Slot,
}

impl Default for Budget {
    fn default() -> Self {
        Self {
            main_feed: Slot::default(),
            depth: vec![Slot::default(); MAX_DEPTH_CONNECTIONS],
            order_update: Slot::default(),
        }
    }
}

impl Budget {
    pub(crate) fn slot_of(&self, socket: Socket) -> Slot {
        match socket {
            Socket::MainFeed => self.main_feed,
            Socket::OrderUpdate => self.order_update,
            Socket::Depth(slot) => self.depth.get(slot).copied().unwrap_or_default(),
        }
    }

    fn change(&mut self, socket: Socket, apply: impl FnOnce(&mut Slot)) {
        match socket {
            Socket::MainFeed => apply(&mut self.main_feed),
            Socket::OrderUpdate => apply(&mut self.order_update),
            Socket::Depth(slot) => {
                if let Some(held) = self.depth.get_mut(slot) {
                    apply(held);
                }
            }
        }
    }

    pub(crate) fn opened(&mut self, socket: Socket) {
        self.change(socket, |slot| slot.standing = Standing::Open);
    }

    pub(crate) fn closed_cleanly(&mut self, socket: Socket) {
        self.change(socket, |slot| {
            slot.standing = Standing::Closed;
            slot.stale_until_ms = None;
        });
    }

    pub(crate) fn held(&mut self, socket: Socket, now_ms: i64) -> bool {
        let opened = self.slot_of(socket).standing == Standing::Open;
        self.change(socket, |slot| {
            slot.standing = Standing::Closed;
            if opened {
                slot.stale_until_ms = Some(now_ms.saturating_add(HELD_MILLIS));
            }
        });
        opened
    }

    fn reserved(&mut self, socket: Socket) {
        self.change(socket, |slot| {
            if slot.standing == Standing::Closed {
                slot.standing = Standing::Connecting;
            }
        });
    }

    fn slots(&self) -> impl Iterator<Item = Slot> + '_ {
        std::iter::once(self.main_feed)
            .chain(self.depth.iter().copied())
            .chain(std::iter::once(self.order_update))
    }

    pub(crate) fn counted(&self, now_ms: i64) -> usize {
        self.slots().map(|slot| slot.counts_at(now_ms)).sum()
    }

    fn counted_beside(&self, socket: Socket, now_ms: i64) -> usize {
        self.counted(now_ms)
            .saturating_sub(usize::from(self.slot_of(socket).standing.counts()))
    }

    fn lowest_ranked_open_depth(&self) -> Option<usize> {
        self.depth
            .iter()
            .enumerate()
            .filter(|(_, slot)| slot.standing == Standing::Open)
            .map(|(slot, _)| slot)
            .next_back()
    }

    fn soonest_window(&self, now_ms: i64) -> Option<i64> {
        self.slots()
            .filter_map(|slot| slot.stale_until(now_ms))
            .min()
    }

    pub(crate) fn admits(&self, socket: Socket, now_ms: i64) -> Admission {
        if self.counted_beside(socket, now_ms) < DHAN_WEBSOCKETS {
            return Admission::Open;
        }
        if socket.waits_on_a_window() {
            return Admission::Wait {
                until_ms: self
                    .soonest_window(now_ms)
                    .unwrap_or_else(|| now_ms.saturating_add(HELD_MILLIS)),
            };
        }
        match self.lowest_ranked_open_depth() {
            Some(slot) => Admission::CloseDepthFirst { slot },
            None => Admission::Wait {
                until_ms: self
                    .soonest_window(now_ms)
                    .unwrap_or_else(|| now_ms.saturating_add(CLOSE_WAIT_MILLIS)),
            },
        }
    }

    pub(crate) fn reserve(&mut self, socket: Socket, now_ms: i64) -> Admission {
        let admission = self.admits(socket, now_ms);
        if admission == Admission::Open {
            self.reserved(socket);
        }
        admission
    }
}

#[cfg(test)]
#[path = "../../tests/dhan/sockets.rs"]
mod tests;
