use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

use crate::dhan_api::feed_packets::{Frame, Packet, Payload};
use crate::dhan_api::instruments::band::Ladder;
use crate::dhan_api::instruments::master::{ChainKind, OptionType, UnderlyingKey};
use crate::dhan_api::instruments::spot::SpotInstrument;
use crate::dhan_api::instruments::subscription::Subscription;

use super::contract::{
    ContractState, ContractTerms, SpotState, Stamp, StrikePair, UnderlyingState,
};
use super::coverage::{Coverage, SecondTally, Staleness, UniverseReport};
use super::routing::{Location, Route, wire_id};
use super::snapshot::{
    CaptureStats, ContractQuote, EvaluationSnapshot, StrikeSlot, UnderlyingQuote,
};

#[derive(Clone, Debug)]
pub(crate) struct MarketState {
    underlyings: Vec<UnderlyingState>,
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

impl MarketState {
    pub(crate) fn build(
        ladders: &BTreeMap<UnderlyingKey, Ladder>,
        spots: &BTreeMap<UnderlyingKey, SpotInstrument>,
        spot_units: &BTreeMap<UnderlyingKey, i64>,
        per_side: usize,
    ) -> (Self, UniverseReport) {
        let full = per_side * 2 + 1;
        let mut state = Self {
            underlyings: Vec::with_capacity(spots.len()),
            routes: HashMap::with_capacity(spots.len() * (full * 2 + 1)),
            generation: 0,
            universe_version: 1,
            sequence: 0,
            total_contracts: 0,
            newest_update_us: None,
            dirty_contracts: Vec::new(),
            contract_marked: Vec::new(),
            dirty_spots: Vec::new(),
            spot_marked: Vec::new(),
            contract_changed: Vec::new(),
            spot_changed: Vec::new(),
            coverage: Coverage::default(),
            tally: SecondTally::default(),
            sweep: Sweep::default(),
        };
        let mut report = UniverseReport {
            chains: ladders.len(),
            ..UniverseReport::default()
        };

        let mut contract_base = 0_usize;
        for (key, instrument) in spots {
            let Some(spot_id) = wire_id(&instrument.security_id) else {
                report.unroutable += 1;
                continue;
            };
            let ladder = ladders.get(key);
            let priced = spot_units.get(key).copied();
            let at = state.underlyings.len();

            let mut strikes = Vec::new();
            let mut atm = None;
            if let (Some(ladder), Some(spot)) = (ladder, priced) {
                report.priced += 1;
                atm = ladder.atm(spot);
                let selected = ladder.band(spot, per_side);
                if selected.len() < full {
                    report.short.push((key.clone(), selected.len()));
                }
                strikes.reserve(selected.len());
                for strike_units in selected {
                    let Some((call, put)) = ladder.pair_at(strike_units) else {
                        continue;
                    };
                    let (Some(call_id), Some(put_id)) = (wire_id(call), wire_id(put)) else {
                        report.unroutable += 1;
                        continue;
                    };
                    let strike_at = strikes.len();
                    let terms = ContractTerms {
                        lot_size: ladder.lot_size,
                        tick_size_units: ladder.tick_size_units,
                        freeze_quantity: ladder.freeze_quantity,
                    };
                    strikes.push(StrikePair {
                        strike_units,
                        call: ContractState::empty(
                            ladder.segment,
                            call_id,
                            OptionType::Call,
                            terms,
                        ),
                        put: ContractState::empty(ladder.segment, put_id, OptionType::Put, terms),
                    });
                    for (side, (id, option_type)) in
                        [(call_id, OptionType::Call), (put_id, OptionType::Put)]
                            .into_iter()
                            .enumerate()
                    {
                        state.register(
                            Route {
                                segment: ladder.segment,
                                security_id: id,
                            },
                            Location::Contract {
                                underlying: at,
                                strike: strike_at,
                                option_type,
                                flat: contract_base + strike_at * 2 + side,
                            },
                            &mut report,
                        );
                    }
                }
            } else if ladder.is_some() {
                report.unpriced.push(key.clone());
            }

            let strike_count = strikes.len();
            report.legs += strike_count * 2;
            state.register(
                Route {
                    segment: instrument.segment,
                    security_id: spot_id,
                },
                Location::Spot { underlying: at },
                &mut report,
            );
            state.underlyings.push(UnderlyingState {
                key: key.clone(),
                symbol: Arc::from(key.symbol.as_str()),
                expiry: ladder
                    .map_or_else(|| Arc::from(""), |ladder| Arc::from(ladder.expiry.as_str())),
                kind: ladder.map_or(ChainKind::Index, |ladder| ladder.kind),
                lot_size: ladder.map_or(0, |ladder| ladder.lot_size),
                strike_step_units: ladder.map_or(0, |ladder| ladder.step_units),
                subscribed_atm_units: atm,
                contract_base,
                spot: SpotState::seeded(instrument, spot_id, priced),
                strikes,
            });
            contract_base += strike_count * 2;
        }

        state.total_contracts = contract_base;
        state.contract_marked = vec![false; contract_base];
        state.spot_marked = vec![false; state.underlyings.len()];
        state.dirty_contracts = Vec::with_capacity(contract_base);
        state.dirty_spots = Vec::with_capacity(state.underlyings.len());
        state.contract_changed = vec![0; contract_base];
        state.spot_changed = vec![0; state.underlyings.len()];

        (state, report)
    }

    fn register(&mut self, route: Route, location: Location, report: &mut UniverseReport) {
        if self.routes.insert(route, location).is_some() {
            report.duplicate_routes += 1;
        }
    }

    pub(crate) fn coverage(&self) -> Coverage {
        self.coverage
    }

    pub(crate) fn contracts(&self) -> usize {
        self.underlyings
            .iter()
            .map(|underlying| underlying.strikes.len() * 2)
            .sum()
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

    pub(crate) fn capture_into(&mut self, buffer: &mut EvaluationSnapshot, now_us: u64) {
        let written_at = buffer.sequence;
        let latest = written_at == self.sequence;
        self.sequence += 1;
        let full_copy = buffer.generation != self.generation
            || buffer.universe_version != self.universe_version
            || buffer.contracts.len() != self.total_contracts
            || buffer.underlyings.len() != self.underlyings.len();

        let (copied_contracts, copied_underlyings) = if full_copy {
            self.write_everything(buffer);
            (self.total_contracts, self.underlyings.len())
        } else if latest {
            (self.write_dirty(buffer), self.dirty_spots.len())
        } else {
            self.write_since(buffer, written_at)
        };

        buffer.sequence = self.sequence;
        buffer.generation = self.generation;
        buffer.universe_version = self.universe_version;
        buffer.captured_us = now_us;
        buffer.newest_update_us = self.newest_update_us;
        buffer.stats = CaptureStats {
            sequence: self.sequence,
            copied_contracts,
            copied_underlyings,
            tracked_contracts: self.total_contracts,
            full_copy,
            capture_us: 0,
            newest_update_age_us: self.newest_update_us.map(|at| now_us.saturating_sub(at)),
        };
        self.clear_dirty();
    }

    fn write_everything(&self, buffer: &mut EvaluationSnapshot) {
        buffer.contracts.clear();
        buffer.contracts.reserve(self.total_contracts);
        buffer.underlyings.clear();
        buffer.underlyings.reserve(self.underlyings.len());

        for underlying in &self.underlyings {
            let mut slots = Vec::with_capacity(underlying.strikes.len());
            for (at, pair) in underlying.strikes.iter().enumerate() {
                let call = underlying.contract_base + at * 2;
                slots.push(StrikeSlot {
                    strike_units: pair.strike_units,
                    call,
                    put: call + 1,
                });
                buffer
                    .contracts
                    .push(self.project(pair.strike_units, &pair.call));
                buffer
                    .contracts
                    .push(self.project(pair.strike_units, &pair.put));
            }
            buffer.underlyings.push(UnderlyingQuote {
                symbol: Arc::clone(&underlying.symbol),
                expiry: Arc::clone(&underlying.expiry),
                lot_size: underlying.lot_size,
                strike_step_units: underlying.strike_step_units,
                subscribed_atm_units: underlying.subscribed_atm_units,
                spot_units: underlying.spot.last_price_units,
                spot_live: underlying.spot.quote_at.is_live(self.generation),
                stock_option: matches!(underlying.kind, ChainKind::Stock),
                strikes: slots,
            });
        }
    }

    fn write_dirty(&self, buffer: &mut EvaluationSnapshot) -> usize {
        for &flat in &self.dirty_contracts {
            let Some((strike_units, contract)) = self.contract_at(flat) else {
                continue;
            };
            if let Some(slot) = buffer.contracts.get_mut(flat) {
                *slot = self.project(strike_units, contract);
            }
        }
        for &at in &self.dirty_spots {
            self.write_spot(buffer, at);
        }
        self.dirty_contracts.len()
    }

    fn write_since(&self, buffer: &mut EvaluationSnapshot, written_at: u64) -> (usize, usize) {
        let mut contracts = 0;
        for (flat, changed) in self.contract_changed.iter().enumerate() {
            if *changed <= written_at {
                continue;
            }
            let Some((strike_units, contract)) = self.contract_at(flat) else {
                continue;
            };
            if let Some(slot) = buffer.contracts.get_mut(flat) {
                *slot = self.project(strike_units, contract);
                contracts += 1;
            }
        }
        let mut spots = 0;
        for (at, changed) in self.spot_changed.iter().enumerate() {
            if *changed > written_at {
                self.write_spot(buffer, at);
                spots += 1;
            }
        }
        (contracts, spots)
    }

    fn write_spot(&self, buffer: &mut EvaluationSnapshot, at: usize) {
        let Some(underlying) = self.underlyings.get(at) else {
            return;
        };
        if let Some(quote) = buffer.underlyings.get_mut(at) {
            quote.spot_units = underlying.spot.last_price_units;
            quote.spot_live = underlying.spot.quote_at.is_live(self.generation);
            quote.subscribed_atm_units = underlying.subscribed_atm_units;
        }
    }

    fn contract_at(&self, flat: usize) -> Option<(i64, &ContractState)> {
        let underlying = self.underlyings.iter().find(|underlying| {
            flat >= underlying.contract_base
                && flat < underlying.contract_base + underlying.strikes.len() * 2
        })?;
        let offset = flat - underlying.contract_base;
        let pair = underlying.strikes.get(offset / 2)?;
        let contract = if offset.is_multiple_of(2) {
            &pair.call
        } else {
            &pair.put
        };
        Some((pair.strike_units, contract))
    }

    fn project(&self, strike_units: i64, contract: &ContractState) -> ContractQuote {
        ContractQuote {
            segment: contract.segment,
            security_id: contract.security_id,
            option_type: contract.option_type,
            strike_units,
            terms: contract.terms,
            depth: contract.depth,
            book_revision: contract.book_revision,
            book_live: contract.depth_at.is_live(self.generation),
            observed_us: contract.last_update_at.observed_at(self.generation),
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
        let mut instruments = Vec::with_capacity(self.contracts());
        for underlying in &self.underlyings {
            for pair in &underlying.strikes {
                for contract in [&pair.call, &pair.put] {
                    instruments.push(Subscription {
                        segment: contract.segment,
                        security_id: contract.security_id.to_string(),
                    });
                }
            }
        }
        instruments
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
                let unswept = previous.sweep != sweep;
                let mut next = previous.updated(&packet.payload, stamp);
                next.last_update_at = next.last_update_at.mark(stamp);
                next.sweep = sweep;
                *pair.side_mut(option_type) = next;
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
                self.mark_contract_dirty(flat);
            }
        }
        self.newest_update_us = Some(
            self.newest_update_us
                .map_or(stamp.monotonic_us, |at| at.max(stamp.monotonic_us)),
        );
        true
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
#[path = "../../tests/market_data/state.rs"]
mod tests;
