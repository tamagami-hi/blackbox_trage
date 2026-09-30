use crate::dhan::instruments::master::UnderlyingKey;

use super::contract::Freshness;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct Staleness {
    pub(crate) oldest_at_us: Option<u64>,
    pub(crate) missing: usize,
    pub(crate) tracked: usize,
}

impl Staleness {
    pub(super) fn consider(&mut self, freshness: Freshness, generation: u32) {
        self.tracked += 1;
        match freshness.observed_at(generation) {
            Some(at) => {
                self.oldest_at_us =
                    Some(self.oldest_at_us.map_or(at, |current: u64| current.min(at)));
            }
            None => self.missing += 1,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct Coverage {
    pub(crate) contracts_live: usize,
    pub(crate) depth_live: usize,
    pub(crate) updated_last_second: usize,
    pub(crate) updates_last_second: usize,
    pub(crate) updates_this_tick: usize,
    pub(crate) sweep_seen: usize,
    pub(crate) sweeps_completed: u64,
    pub(crate) activity: Staleness,
    pub(crate) books: Staleness,
    pub(crate) packets: u64,
    pub(crate) unsupported: u64,
    pub(crate) unrouted: u64,
    pub(crate) malformed: u64,
    pub(crate) length_mismatch: u64,
    pub(crate) depth_unordered: u64,
    pub(crate) negative_quantity: u64,
    pub(crate) deep_packets: u64,
    pub(crate) deep_routed: u64,
    pub(crate) deep_unrouted: u64,
    pub(crate) deep_malformed: u64,
    pub(crate) deep_length_mismatch: u64,
    pub(crate) deep_unknown_segment: u64,
    pub(crate) deep_unsupported: u64,
    pub(crate) deep_unordered: u64,
    pub(crate) deep_superseded: u64,
    pub(crate) deep_books: usize,
    pub(crate) deep_compared: usize,
}

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct SecondTally {
    pub(super) second: u64,
    pub(super) instruments: usize,
    pub(super) updates: usize,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct UniverseReport {
    pub(crate) chains: usize,
    pub(crate) priced: usize,
    pub(crate) legs: usize,
    pub(crate) unpriced: Vec<UnderlyingKey>,
    pub(crate) short: Vec<(UnderlyingKey, usize)>,
    pub(crate) unroutable: usize,
    pub(crate) duplicate_routes: usize,
    pub(crate) retained: usize,
}
