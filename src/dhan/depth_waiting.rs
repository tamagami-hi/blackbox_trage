use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::Instant;

use tokio::sync::Notify;

use super::depth_packets::{DeepFrame, DeepLevels, DeepPacket, DeepSide};
use super::instruments::segments::ExchangeSegment;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) struct Sided {
    pub(crate) segment: ExchangeSegment,
    pub(crate) security_id: i32,
    pub(crate) side: DeepSide,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Arrived {
    pub(crate) levels: DeepLevels,
    pub(crate) at: Instant,
}

#[derive(Debug, Default)]
struct Held {
    newest: BTreeMap<Sided, Arrived>,
    superseded: u64,
    counts: Counts,
    subscribed: BTreeMap<(ExchangeSegment, i32), Instant>,
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Counts {
    pub(crate) malformed: u64,
    pub(crate) length_mismatch: u64,
    pub(crate) unknown_segment: u64,
    pub(crate) unsupported: u64,
    pub(crate) unordered: u64,
}

#[derive(Debug, Default)]
pub(crate) struct Waiting {
    held: Mutex<Held>,
    ready: Notify,
}

pub(crate) struct Taken {
    pub(crate) packets: Vec<(Sided, Arrived)>,
    pub(crate) superseded: u64,
    pub(crate) counts: Counts,
    pub(crate) subscribed: BTreeMap<(ExchangeSegment, i32), Instant>,
}

impl Waiting {
    pub(crate) fn offer(&self, frame: DeepFrame, at: Instant) {
        let mut held = self.held.lock().unwrap_or_else(|poisoned| {
            self.held.clear_poison();
            poisoned.into_inner()
        });
        held.counts.malformed += frame.malformed;
        held.counts.length_mismatch += frame.length_mismatch;
        held.counts.unknown_segment += frame.unknown_segment;
        held.counts.unsupported += frame.unsupported;
        held.counts.unordered += frame.unordered;
        for packet in frame.packets {
            let DeepPacket {
                segment,
                security_id,
                side,
                levels,
            } = packet;
            let key = Sided {
                segment,
                security_id,
                side,
            };
            if held.newest.insert(key, Arrived { levels, at }).is_some() {
                held.superseded += 1;
            }
        }
        drop(held);
        self.ready.notify_one();
    }

    pub(crate) fn subscribed(
        &self,
        contracts: impl IntoIterator<Item = (ExchangeSegment, i32)>,
        at: Instant,
    ) {
        let mut held = self.held.lock().unwrap_or_else(|poisoned| {
            self.held.clear_poison();
            poisoned.into_inner()
        });
        for contract in contracts {
            held.subscribed.insert(contract, at);
        }
    }

    pub(crate) fn take(&self) -> Taken {
        let mut held = self.held.lock().unwrap_or_else(|poisoned| {
            self.held.clear_poison();
            poisoned.into_inner()
        });
        Taken {
            packets: std::mem::take(&mut held.newest).into_iter().collect(),
            superseded: std::mem::take(&mut held.superseded),
            counts: std::mem::take(&mut held.counts),
            subscribed: std::mem::take(&mut held.subscribed),
        }
    }

    pub(crate) fn waiting(&self) -> usize {
        self.held
            .lock()
            .map(|held| held.newest.len())
            .unwrap_or_default()
    }

    pub(crate) async fn ready(&self) {
        loop {
            if self.waiting() > 0 {
                return;
            }
            self.ready.notified().await;
        }
    }
}

#[cfg(test)]
#[path = "../../tests/dhan/depth_waiting.rs"]
mod tests;
