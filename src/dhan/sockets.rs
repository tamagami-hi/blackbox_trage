use serde::Serialize;

use super::depth_slots::MAX_DEPTH_CONNECTIONS;

pub(crate) const DHAN_WEBSOCKETS: usize = 5;
pub(crate) const HELD_MILLIS: i64 = 40_000;
pub(crate) const HELD_EVIDENCE: &str = "dhan-ping-timeout-40s-documented";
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
#[serde(tag = "standing", rename_all = "snake_case")]
pub(crate) enum Standing {
    #[default]
    Closed,
    Open,
    Held {
        until_ms: i64,
    },
}

impl Standing {
    pub(crate) fn counts_at(self, now_ms: i64) -> bool {
        match self {
            Self::Closed => false,
            Self::Open => true,
            Self::Held { until_ms } => now_ms < until_ms,
        }
    }

    pub(crate) fn held_until(self, now_ms: i64) -> Option<i64> {
        match self {
            Self::Held { until_ms } if now_ms < until_ms => Some(until_ms),
            _ => None,
        }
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
    pub(crate) main_feed: Standing,
    pub(crate) depth: Vec<Standing>,
    pub(crate) order_update: Standing,
}

impl Default for Budget {
    fn default() -> Self {
        Self {
            main_feed: Standing::Closed,
            depth: vec![Standing::Closed; MAX_DEPTH_CONNECTIONS],
            order_update: Standing::Closed,
        }
    }
}

impl Budget {
    fn standing_of(&self, socket: Socket) -> Standing {
        match socket {
            Socket::MainFeed => self.main_feed,
            Socket::OrderUpdate => self.order_update,
            Socket::Depth(slot) => self.depth.get(slot).copied().unwrap_or_default(),
        }
    }

    fn set(&mut self, socket: Socket, standing: Standing) {
        match socket {
            Socket::MainFeed => self.main_feed = standing,
            Socket::OrderUpdate => self.order_update = standing,
            Socket::Depth(slot) => {
                if let Some(held) = self.depth.get_mut(slot) {
                    *held = standing;
                }
            }
        }
    }

    pub(crate) fn opened(&mut self, socket: Socket) {
        self.set(socket, Standing::Open);
    }

    pub(crate) fn closed_cleanly(&mut self, socket: Socket) {
        self.set(socket, Standing::Closed);
    }

    pub(crate) fn held(&mut self, socket: Socket, now_ms: i64) {
        self.set(
            socket,
            Standing::Held {
                until_ms: now_ms.saturating_add(HELD_MILLIS),
            },
        );
    }

    pub(crate) fn counted(&self, now_ms: i64) -> usize {
        std::iter::once(self.main_feed)
            .chain(self.depth.iter().copied())
            .chain(std::iter::once(self.order_update))
            .filter(|standing| standing.counts_at(now_ms))
            .count()
    }

    fn lowest_ranked_open_depth(&self) -> Option<usize> {
        self.depth
            .iter()
            .enumerate()
            .filter(|(_, standing)| **standing == Standing::Open)
            .map(|(slot, _)| slot)
            .next_back()
    }

    fn soonest_window(&self, now_ms: i64) -> Option<i64> {
        std::iter::once(self.main_feed)
            .chain(self.depth.iter().copied())
            .chain(std::iter::once(self.order_update))
            .filter_map(|standing| standing.held_until(now_ms))
            .min()
    }

    pub(crate) fn admits(&self, socket: Socket, now_ms: i64) -> Admission {
        let mut without = self.clone();
        if self.standing_of(socket) == Standing::Open {
            without.set(socket, Standing::Closed);
        }
        if without.counted(now_ms) < DHAN_WEBSOCKETS {
            return Admission::Open;
        }
        if socket.waits_on_a_window() {
            return match without.soonest_window(now_ms) {
                Some(until_ms) => Admission::Wait { until_ms },
                None => Admission::Wait {
                    until_ms: now_ms.saturating_add(HELD_MILLIS),
                },
            };
        }
        match without.lowest_ranked_open_depth() {
            Some(slot) => Admission::CloseDepthFirst { slot },
            None => Admission::Wait {
                until_ms: without
                    .soonest_window(now_ms)
                    .unwrap_or_else(|| now_ms.saturating_add(CLOSE_WAIT_MILLIS)),
            },
        }
    }
}

#[cfg(test)]
#[path = "../../tests/dhan/sockets.rs"]
mod tests;
