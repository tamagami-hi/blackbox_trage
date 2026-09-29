use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::dhan::feed_packets::{Frame, Packet, Payload};
use crate::dhan::instruments::master::OptionType;
use crate::dhan::instruments::subscription::Subscription;

use super::contract::{ContractState, Stamp, UnderlyingState};
use super::coverage::{Coverage, SecondTally, Staleness};
use super::deep::DeepBook;
use super::routing::{Location, Route};

#[derive(Clone, Debug)]
pub(crate) struct MarketState {
    underlyings: Vec<UnderlyingState>,
    retained: Vec<Retained>,
    ladder_contracts: usize,
    routes: HashMap<Route, Location>,
    generation: u32,
    universe_version: u64,
    sequence: u64,
    total_contracts: usize,
    newest_update_us: Option<u64>,
    dirty_contracts: Vec<usize>,
    contract_marked: Vec<bool>,
    dirty_spots: Vec<usize>,
    spot_marked: Vec<bool>,
    contract_changed: Vec<u64>,
    spot_changed: Vec<u64>,
    coverage: Coverage,
    tally: SecondTally,
    sweep: Sweep,
    deep: BTreeMap<usize, DeepBook>,
    deep_watched: BTreeSet<usize>,
}

#[derive(Clone, Copy, Debug)]
struct Retained {
    strike_units: i64,
    contract: ContractState,
}

#[derive(Clone, Copy, Debug)]
struct Sweep {
    id: u32,
    seen: usize,
    started_us: Option<u64>,
}

impl Default for Sweep {
    fn default() -> Self {
        Self {
            id: 1,
            seen: 0,
            started_us: None,
        }
    }
}

mod build;
mod capture;
mod deep;

impl MarketState {
    pub(crate) fn coverage(&self) -> Coverage {
        self.coverage
    }

    pub(crate) const fn contracts(&self) -> usize {
        self.total_contracts
    }

    pub(crate) fn begin_generation(&mut self) -> u32 {
        self.generation += 1;
        self.coverage.spots_live = 0;
        self.coverage.contracts_live = 0;
        self.coverage.depth_live = 0;
        self.coverage.updated_last_second = 0;
        self.coverage.updates_last_second = 0;
        self.coverage.updates_this_tick = 0;
        self.coverage.sweep_seen = 0;
        self.coverage.activity = Staleness::default();
        self.coverage.books = Staleness::default();
        self.coverage.spot_quotes = Staleness::default();
        self.tally = SecondTally::default();
        self.sweep = Sweep {
            id: self.sweep.id.wrapping_add(1),
            seen: 0,
            started_us: None,
        };
        self.newest_update_us = None;
        self.clear_dirty();
        self.refresh_staleness();
        self.generation
    }

    fn clear_dirty(&mut self) {
        for flat in self.dirty_contracts.drain(..) {
            if let Some(marked) = self.contract_marked.get_mut(flat) {
                *marked = false;
            }
        }
        for underlying in self.dirty_spots.drain(..) {
            if let Some(marked) = self.spot_marked.get_mut(underlying) {
                *marked = false;
            }
        }
    }

    pub(crate) fn spot_subscriptions(&self) -> Vec<Subscription> {
        let unique: BTreeSet<Subscription> = self
            .underlyings
            .iter()
            .map(|underlying| Subscription {
                segment: underlying.spot.segment,
                security_id: underlying.spot.security_id.to_string(),
            })
            .collect();
        unique.into_iter().collect()
    }

    pub(crate) fn option_subscriptions(&self) -> Vec<Subscription> {
        let ladders = self
            .underlyings
            .iter()
            .flat_map(|underlying| underlying.strikes.iter())
            .flat_map(|pair| [&pair.call, &pair.put]);
        let held = self.retained.iter().map(|held| &held.contract);
        ladders
            .chain(held)
            .map(|contract| Subscription {
                segment: contract.segment,
                security_id: contract.security_id.to_string(),
            })
            .collect()
    }

    pub(crate) fn apply_frame(
        &mut self,
        frame: &Frame,
        now_us: u64,
        sweeps: &mut Vec<u64>,
    ) -> Option<i16> {
        self.coverage.unsupported += frame.unsupported.len() as u64;
        self.coverage.unrouted += frame.unknown_segment;
        self.coverage.malformed += frame.malformed;
        self.coverage.length_mismatch += frame.length_mismatch;
        self.coverage.depth_unordered += frame.depth_unordered;
        self.coverage.negative_quantity += frame.negative_quantity;

        let second = now_us / 1_000_000;
        let rolled = second != self.tally.second;
        if rolled {
            let completed = second == self.tally.second + 1;
            self.coverage.updated_last_second = if completed { self.tally.instruments } else { 0 };
            self.coverage.updates_last_second = if completed { self.tally.updates } else { 0 };
            self.tally = SecondTally {
                second,
                instruments: 0,
                updates: 0,
            };
        }

        let mut disconnect = None;
        let mut routed = 0;
        let stamp = Stamp {
            monotonic_us: now_us,
            generation: self.generation,
        };
        for packet in &frame.packets {
            self.coverage.packets += 1;
            if let Payload::Disconnect { reason } = packet.payload {
                disconnect = Some(reason);
                continue;
            }
            if self.apply(packet, stamp, second) {
                routed += 1;
                self.close_sweep(now_us, sweeps);
            } else {
                self.coverage.unrouted += 1;
            }
        }
        self.tally.updates += routed;
        self.coverage.updates_this_tick = routed;
        self.coverage.sweep_seen = self.sweep.seen;
        if rolled {
            self.refresh_staleness();
        }
        disconnect
    }

    fn refresh_staleness(&mut self) {
        let generation = self.generation;
        let mut activity = Staleness::default();
        let mut books = Staleness::default();
        let mut spot_quotes = Staleness::default();

        for underlying in &self.underlyings {
            activity.consider(underlying.spot.last_update_at, generation);
            spot_quotes.consider(underlying.spot.quote_at, generation);
            for pair in &underlying.strikes {
                for contract in [&pair.call, &pair.put] {
                    activity.consider(contract.last_update_at, generation);
                    books.consider(contract.depth_at, generation);
                }
            }
        }

        self.coverage.activity = activity;
        self.coverage.books = books;
        self.coverage.spot_quotes = spot_quotes;
    }

    fn close_sweep(&mut self, now_us: u64, sweeps: &mut Vec<u64>) {
        if self.routes.is_empty() || self.sweep.seen < self.routes.len() {
            return;
        }
        if let Some(started) = self.sweep.started_us {
            sweeps.push(now_us.saturating_sub(started));
            self.coverage.sweeps_completed += 1;
        }
        self.sweep = Sweep {
            id: self.sweep.id.wrapping_add(1),
            seen: 0,
            started_us: Some(now_us),
        };
    }

    fn mark_swept(&mut self, now_us: u64) {
        self.sweep.seen += 1;
        if self.sweep.started_us.is_none() {
            self.sweep.started_us = Some(now_us);
        }
    }

    fn apply(&mut self, packet: &Packet, stamp: Stamp, second: u64) -> bool {
        let route = Route {
            segment: packet.segment,
            security_id: packet.security_id,
        };
        let Some(location) = self.routes.get(&route).copied() else {
            return false;
        };
        let generation = self.generation;
        let sweep = self.sweep.id;

        match location {
            Location::Spot { underlying } => {
                let Some(state) = self.underlyings.get_mut(underlying) else {
                    return false;
                };
                let was_live = state.spot.quote_at.is_live(generation);
                let counted = state.spot.last_update_at.counted_in(generation, second);
                let unswept = state.spot.sweep != sweep;
                let mut next = state.spot.updated(&packet.payload, stamp);
                next.last_update_at = next.last_update_at.mark(stamp);
                next.sweep = sweep;
                state.spot = next;
                if !was_live && state.spot.quote_at.is_live(generation) {
                    self.coverage.spots_live += 1;
                }
                if !counted {
                    self.tally.instruments += 1;
                }
                if unswept {
                    self.mark_swept(stamp.monotonic_us);
                }
                self.mark_spot_dirty(underlying);
            }
            Location::Contract {
                underlying,
                strike,
                option_type,
                flat,
            } => {
                let Some(pair) = self
                    .underlyings
                    .get_mut(underlying)
                    .and_then(|state| state.strikes.get_mut(strike))
                else {
                    return false;
                };
                let previous = *pair.side(option_type);
                let next = self.advanced(previous, packet, stamp, second);
                if let Some(pair) = self
                    .underlyings
                    .get_mut(underlying)
                    .and_then(|state| state.strikes.get_mut(strike))
                {
                    *pair.side_mut(option_type) = next;
                }
                self.mark_contract_dirty(flat);
            }
            Location::Retained { at } => {
                let Some(held) = self.retained.get(at) else {
                    return false;
                };
                let next = self.advanced(held.contract, packet, stamp, second);
                if let Some(held) = self.retained.get_mut(at) {
                    held.contract = next;
                }
                self.mark_contract_dirty(self.ladder_contracts + at);
            }
        }
        self.newest_update_us = Some(
            self.newest_update_us
                .map_or(stamp.monotonic_us, |at| at.max(stamp.monotonic_us)),
        );
        true
    }

    fn advanced(
        &mut self,
        previous: ContractState,
        packet: &Packet,
        stamp: Stamp,
        second: u64,
    ) -> ContractState {
        let generation = self.generation;
        let unswept = previous.sweep != self.sweep.id;
        let mut next = previous.updated(&packet.payload, stamp);
        next.last_update_at = next.last_update_at.mark(stamp);
        next.sweep = self.sweep.id;
        if !previous.quote_at.is_live(generation) && next.quote_at.is_live(generation) {
            self.coverage.contracts_live += 1;
        }
        if !previous.depth_at.is_live(generation) && next.depth_at.is_live(generation) {
            self.coverage.depth_live += 1;
        }
        if !previous.last_update_at.counted_in(generation, second) {
            self.tally.instruments += 1;
        }
        if unswept {
            self.mark_swept(stamp.monotonic_us);
        }
        next
    }

    fn mark_contract_dirty(&mut self, flat: usize) {
        if let Some(changed) = self.contract_changed.get_mut(flat) {
            *changed = self.sequence + 1;
        }
        if let Some(marked) = self.contract_marked.get_mut(flat)
            && !*marked
        {
            *marked = true;
            self.dirty_contracts.push(flat);
        }
    }

    fn mark_spot_dirty(&mut self, underlying: usize) {
        if let Some(changed) = self.spot_changed.get_mut(underlying) {
            *changed = self.sequence + 1;
        }
        if let Some(marked) = self.spot_marked.get_mut(underlying)
            && !*marked
        {
            *marked = true;
            self.dirty_spots.push(underlying);
        }
    }

    pub(crate) fn first_live_spot(&self, now_us: u64) -> Option<String> {
        self.underlyings
            .iter()
            .find(|underlying| underlying.spot.quote_at.is_live(self.generation))
            .map(|underlying| underlying.describe(now_us, self.generation))
    }

    pub(crate) fn first_live_book(&self, now_us: u64) -> Option<String> {
        for underlying in &self.underlyings {
            for pair in &underlying.strikes {
                for option_type in [OptionType::Call, OptionType::Put] {
                    let contract = pair.side(option_type);
                    if contract.depth_at.is_live(self.generation) {
                        return Some(format!(
                            "{} {} | {}",
                            underlying.key.symbol,
                            underlying.expiry,
                            contract.describe(pair.strike_units, now_us, self.generation)
                        ));
                    }
                }
            }
        }
        None
    }
}

#[cfg(test)]
#[path = "../../../tests/market_data/state.rs"]
mod tests;
