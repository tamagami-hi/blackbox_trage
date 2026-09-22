use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::dhan_api::feed_packets::{Depth, Frame, OpenInterest, Packet, Payload, Quote};
use crate::dhan_api::instruments::band::Ladder;
use crate::dhan_api::instruments::master::{
    ChainKind, OptionType, STRIKE_SCALE, SpotKind, UnderlyingKey,
};
use crate::dhan_api::instruments::segments::ExchangeSegment;
use crate::dhan_api::instruments::spot::SpotInstrument;
use crate::dhan_api::instruments::subscription::Subscription;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Stamp {
    pub(crate) monotonic_us: u64,
    pub(crate) generation: u32,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct Freshness {
    stamp: Option<Stamp>,
}

impl Freshness {
    fn mark(self, stamp: Stamp) -> Self {
        Self { stamp: Some(stamp) }
    }

    pub(crate) fn is_live(self, generation: u32) -> bool {
        self.stamp
            .is_some_and(|stamp| stamp.generation == generation)
    }

    pub(crate) fn ever_received(self) -> bool {
        self.stamp.is_some()
    }

    fn counted_in(self, generation: u32, second: u64) -> bool {
        self.stamp.is_some_and(|stamp| {
            stamp.generation == generation && stamp.monotonic_us / 1_000_000 == second
        })
    }

    fn observed_at(self, generation: u32) -> Option<u64> {
        self.stamp
            .filter(|stamp| stamp.generation == generation)
            .map(|stamp| stamp.monotonic_us)
    }

    pub(crate) fn age_us(self, now_us: u64, generation: u32) -> Option<u64> {
        self.stamp
            .filter(|stamp| stamp.generation == generation)
            .map(|stamp| now_us.saturating_sub(stamp.monotonic_us))
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum PriceSource {
    RestSeed,
    Feed,
}

impl PriceSource {
    const fn label(self) -> &'static str {
        match self {
            Self::RestSeed => "rest",
            Self::Feed => "feed",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct SpotState {
    pub(crate) segment: ExchangeSegment,
    pub(crate) security_id: i32,
    pub(crate) kind: SpotKind,
    pub(crate) last_price_units: Option<i64>,
    pub(crate) last_trade_at: Option<i32>,
    pub(crate) previous_close_units: Option<i64>,
    pub(crate) previous_open_interest: u32,
    pub(crate) source: PriceSource,
    pub(crate) quote_at: Freshness,
    pub(crate) supplemental_at: Freshness,
    pub(crate) last_update_at: Freshness,
    pub(crate) sweep: u32,
}

impl SpotState {
    fn seeded(instrument: &SpotInstrument, security_id: i32, price_units: Option<i64>) -> Self {
        Self {
            segment: instrument.segment,
            security_id,
            kind: instrument.kind,
            last_price_units: price_units,
            last_trade_at: None,
            previous_close_units: None,
            previous_open_interest: 0,
            source: PriceSource::RestSeed,
            quote_at: Freshness::default(),
            supplemental_at: Freshness::default(),
            last_update_at: Freshness::default(),
            sweep: 0,
        }
    }

    fn updated(self, payload: &Payload, stamp: Stamp) -> Self {
        match payload {
            Payload::Ticker {
                last_price_units,
                last_trade_at,
            } => Self {
                last_price_units: last_price_units.or(self.last_price_units),
                last_trade_at: Some(*last_trade_at),
                source: PriceSource::Feed,
                quote_at: self.quote_at.mark(stamp),
                ..self
            },
            Payload::Quote(quote) => Self {
                last_price_units: quote.last_price_units.or(self.last_price_units),
                last_trade_at: Some(quote.last_trade_at),
                source: PriceSource::Feed,
                quote_at: self.quote_at.mark(stamp),
                ..self
            },
            Payload::Full(book) => Self {
                last_price_units: book.quote.last_price_units.or(self.last_price_units),
                last_trade_at: Some(book.quote.last_trade_at),
                source: PriceSource::Feed,
                quote_at: self.quote_at.mark(stamp),
                ..self
            },
            Payload::PreviousClose {
                close_units,
                previous_open_interest,
            } => Self {
                previous_close_units: close_units.or(self.previous_close_units),
                previous_open_interest: *previous_open_interest,
                supplemental_at: self.supplemental_at.mark(stamp),
                ..self
            },
            Payload::OpenInterest(open_interest) => Self {
                previous_open_interest: *open_interest,
                supplemental_at: self.supplemental_at.mark(stamp),
                ..self
            },
            Payload::Disconnect { .. } => self,
        }
    }

    pub(crate) fn describe(&self, now_us: u64, generation: u32) -> String {
        format!(
            "{} spot id {} {} ltp {} ({}, {}) ltt {} prev close {} prev oi {}",
            self.segment.as_str(),
            self.security_id,
            match self.kind {
                SpotKind::Index => "index",
                SpotKind::Equity => "equity",
            },
            rupees(self.last_price_units),
            self.source.label(),
            age(self.quote_at, now_us, generation),
            self.last_trade_at
                .map_or_else(|| "none".to_owned(), |at| at.to_string()),
            rupees(self.previous_close_units),
            self.previous_open_interest
        )
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct ContractTerms {
    pub(crate) lot_size: u32,
    pub(crate) tick_size_units: i64,
    pub(crate) freeze_quantity: u32,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct ContractState {
    pub(crate) segment: ExchangeSegment,
    pub(crate) security_id: i32,
    pub(crate) option_type: OptionType,
    pub(crate) terms: ContractTerms,
    pub(crate) quote: Quote,
    pub(crate) open_interest: OpenInterest,
    pub(crate) previous_close_units: Option<i64>,
    pub(crate) previous_open_interest: u32,
    pub(crate) depth: Depth,
    pub(crate) quote_at: Freshness,
    pub(crate) depth_at: Freshness,
    pub(crate) supplemental_at: Freshness,
    pub(crate) last_update_at: Freshness,
    pub(crate) sweep: u32,
}

impl ContractState {
    fn empty(
        segment: ExchangeSegment,
        security_id: i32,
        option_type: OptionType,
        terms: ContractTerms,
    ) -> Self {
        Self {
            segment,
            security_id,
            option_type,
            terms,
            quote: Quote::default(),
            open_interest: OpenInterest::default(),
            previous_close_units: None,
            previous_open_interest: 0,
            depth: Depth::default(),
            quote_at: Freshness::default(),
            depth_at: Freshness::default(),
            supplemental_at: Freshness::default(),
            last_update_at: Freshness::default(),
            sweep: 0,
        }
    }

    fn updated(self, payload: &Payload, stamp: Stamp) -> Self {
        match payload {
            Payload::Ticker {
                last_price_units,
                last_trade_at,
            } => Self {
                quote: Quote {
                    last_price_units: last_price_units.or(self.quote.last_price_units),
                    last_trade_at: *last_trade_at,
                    ..self.quote
                },
                quote_at: self.quote_at.mark(stamp),
                ..self
            },
            Payload::Quote(quote) => Self {
                quote: *quote,
                quote_at: self.quote_at.mark(stamp),
                ..self
            },
            Payload::Full(book) => Self {
                quote: book.quote,
                open_interest: book.open_interest,
                depth: book.depth,
                quote_at: self.quote_at.mark(stamp),
                depth_at: self.depth_at.mark(stamp),
                ..self
            },
            Payload::OpenInterest(open_interest) => Self {
                open_interest: OpenInterest {
                    current: *open_interest,
                    ..self.open_interest
                },
                supplemental_at: self.supplemental_at.mark(stamp),
                ..self
            },
            Payload::PreviousClose {
                close_units,
                previous_open_interest,
            } => Self {
                previous_close_units: close_units.or(self.previous_close_units),
                previous_open_interest: *previous_open_interest,
                supplemental_at: self.supplemental_at.mark(stamp),
                ..self
            },
            Payload::Disconnect { .. } => self,
        }
    }

    pub(crate) fn describe(&self, strike_units: i64, now_us: u64, generation: u32) -> String {
        let quote = &self.quote;
        let mut text = format!(
            "{} {} id {} lot {} ltp {} ltq {} ltt {} atp {} volume {} buy qty {} sell qty {} \
             oi {} (day {}..{}) day o/c/h/l {}/{}/{}/{} prev close {} prev oi {} quote {} book {} \
             supplemental {}",
            rupees(Some(strike_units)),
            match self.option_type {
                OptionType::Call => "CE",
                OptionType::Put => "PE",
            },
            self.security_id,
            self.terms.lot_size,
            rupees(quote.last_price_units),
            quote.last_quantity,
            quote.last_trade_at,
            rupees(quote.average_price_units),
            quote.volume,
            quote.total_buy_quantity,
            quote.total_sell_quantity,
            self.open_interest.current,
            self.open_interest.day_low,
            self.open_interest.day_high,
            rupees(quote.day.open_units),
            rupees(quote.day.close_units),
            rupees(quote.day.high_units),
            rupees(quote.day.low_units),
            rupees(self.previous_close_units),
            self.previous_open_interest,
            age(self.quote_at, now_us, generation),
            age(self.depth_at, now_us, generation),
            age(self.supplemental_at, now_us, generation)
        );
        for (level, entry) in self.depth.iter().enumerate() {
            text.push_str(&format!(
                " | L{} {}x{}@{}{} / {}x{}@{}{}",
                level + 1,
                entry.bid.orders,
                entry.bid.quantity,
                rupees(entry.bid.price_units),
                if entry.bid.is_available() { "" } else { "*" },
                entry.ask.orders,
                entry.ask.quantity,
                rupees(entry.ask.price_units),
                if entry.ask.is_available() { "" } else { "*" }
            ));
        }
        text
    }
}

fn age(freshness: Freshness, now_us: u64, generation: u32) -> String {
    match freshness.age_us(now_us, generation) {
        Some(age) => format!("{}ms", age / 1_000),
        None if freshness.ever_received() => "stale".to_owned(),
        None => "never".to_owned(),
    }
}

fn rupees(units: Option<i64>) -> String {
    units.map_or_else(
        || "none".to_owned(),
        |units| format!("{:.2}", units as f64 / STRIKE_SCALE),
    )
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct StrikePair {
    pub(crate) strike_units: i64,
    pub(crate) call: ContractState,
    pub(crate) put: ContractState,
}

impl StrikePair {
    fn side(&self, option_type: OptionType) -> &ContractState {
        match option_type {
            OptionType::Call => &self.call,
            OptionType::Put => &self.put,
        }
    }

    fn side_mut(&mut self, option_type: OptionType) -> &mut ContractState {
        match option_type {
            OptionType::Call => &mut self.call,
            OptionType::Put => &mut self.put,
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct UnderlyingState {
    pub(crate) key: UnderlyingKey,
    pub(crate) expiry: String,
    pub(crate) kind: ChainKind,
    pub(crate) lot_size: u32,
    pub(crate) strike_step_units: i64,
    pub(crate) subscribed_atm_units: Option<i64>,
    pub(crate) spot: SpotState,
    pub(crate) strikes: Vec<StrikePair>,
}

impl UnderlyingState {
    pub(crate) fn describe(&self, now_us: u64, generation: u32) -> String {
        format!(
            "{} {} {} expiry {} lot {} step {} atm {} strikes {} · {}",
            self.key.segment.as_str(),
            self.key.symbol,
            match self.kind {
                ChainKind::Index => "index",
                ChainKind::Stock => "stock",
            },
            if self.expiry.is_empty() {
                "none"
            } else {
                self.expiry.as_str()
            },
            self.lot_size,
            rupees(Some(self.strike_step_units)),
            rupees(self.subscribed_atm_units),
            self.strikes.len(),
            self.spot.describe(now_us, generation)
        )
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
struct Route {
    segment: ExchangeSegment,
    security_id: i32,
}

#[derive(Clone, Copy, Debug)]
enum Location {
    Spot {
        underlying: usize,
    },
    Contract {
        underlying: usize,
        strike: usize,
        option_type: OptionType,
    },
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct Staleness {
    pub(crate) oldest_at_us: Option<u64>,
    pub(crate) missing: usize,
    pub(crate) tracked: usize,
}

impl Staleness {
    fn consider(&mut self, freshness: Freshness, generation: u32) {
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
    pub(crate) spots_live: usize,
    pub(crate) contracts_live: usize,
    pub(crate) depth_live: usize,
    pub(crate) updated_last_second: usize,
    pub(crate) updates_last_second: usize,
    pub(crate) updates_this_tick: usize,
    pub(crate) sweep_seen: usize,
    pub(crate) sweeps_completed: u64,
    pub(crate) activity: Staleness,
    pub(crate) books: Staleness,
    pub(crate) spot_quotes: Staleness,
    pub(crate) packets: u64,
    pub(crate) unsupported: u64,
    pub(crate) unrouted: u64,
    pub(crate) malformed: u64,
    pub(crate) length_mismatch: u64,
    pub(crate) depth_unordered: u64,
    pub(crate) negative_quantity: u64,
}

#[derive(Clone, Copy, Debug, Default)]
struct SecondTally {
    second: u64,
    instruments: usize,
    updates: usize,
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
}

#[derive(Clone, Debug)]
pub(crate) struct MarketState {
    underlyings: Vec<UnderlyingState>,
    routes: HashMap<Route, Location>,
    generation: u32,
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

fn wire_id(security_id: &str) -> Option<i32> {
    let parsed = security_id.parse::<i32>().ok()?;
    (parsed > 0 && parsed.to_string() == security_id).then_some(parsed)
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
            coverage: Coverage::default(),
            tally: SecondTally::default(),
            sweep: Sweep::default(),
        };
        let mut report = UniverseReport {
            chains: ladders.len(),
            ..UniverseReport::default()
        };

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
                    for (id, option_type) in
                        [(call_id, OptionType::Call), (put_id, OptionType::Put)]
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
                            },
                            &mut report,
                        );
                    }
                }
            } else if ladder.is_some() {
                report.unpriced.push(key.clone());
            }

            report.legs += strikes.len() * 2;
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
                expiry: ladder
                    .map(|ladder| ladder.expiry.clone())
                    .unwrap_or_default(),
                kind: ladder.map_or(ChainKind::Index, |ladder| ladder.kind),
                lot_size: ladder.map_or(0, |ladder| ladder.lot_size),
                strike_step_units: ladder.map_or(0, |ladder| ladder.step_units),
                subscribed_atm_units: atm,
                spot: SpotState::seeded(instrument, spot_id, priced),
                strikes,
            });
        }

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
        self.refresh_staleness();
        self.generation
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
            }
            Location::Contract {
                underlying,
                strike,
                option_type,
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
            }
        }
        true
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
#[path = "../tests/market_data/state.rs"]
mod tests;
