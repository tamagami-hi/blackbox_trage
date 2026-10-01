use serde::Serialize;

pub(crate) const DHAN_WEBSOCKETS: usize = 5;
pub(crate) const HELD_MILLIS: i64 = 40_000;
pub(crate) const HELD_EVIDENCE: &str = "dhan-ping-timeout-40s-documented-unverified";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Socket {
    MainFeed,
    OrderUpdate,
}

impl Socket {
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::MainFeed => "main feed",
            Self::OrderUpdate => "order update",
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

#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct Budget {
    pub(crate) main_feed: Slot,
    pub(crate) order_update: Slot,
}

impl Budget {
    pub(crate) fn slot_of(&self, socket: Socket) -> Slot {
        match socket {
            Socket::MainFeed => self.main_feed,
            Socket::OrderUpdate => self.order_update,
        }
    }

    fn change(&mut self, socket: Socket, apply: impl FnOnce(&mut Slot)) {
        match socket {
            Socket::MainFeed => apply(&mut self.main_feed),
            Socket::OrderUpdate => apply(&mut self.order_update),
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

    fn slots(&self) -> impl Iterator<Item = Slot> + '_ {
        [self.main_feed, self.order_update].into_iter()
    }

    pub(crate) fn counted(&self, now_ms: i64) -> usize {
        self.slots().map(|slot| slot.counts_at(now_ms)).sum()
    }

    pub(crate) fn reserve(&mut self, socket: Socket) {
        self.change(socket, |slot| {
            if slot.standing == Standing::Closed {
                slot.standing = Standing::Connecting;
            }
        });
    }
}

#[cfg(test)]
#[path = "../../tests/dhan/sockets.rs"]
mod tests;
