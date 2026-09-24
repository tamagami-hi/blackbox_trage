use std::sync::Arc;

use crate::dhan_api::feed_packets::{Depth, OpenInterest, Payload, Quote};
use crate::dhan_api::instruments::master::{
    ChainKind, OptionType, STRIKE_SCALE, SpotKind, UnderlyingKey,
};
use crate::dhan_api::instruments::segments::ExchangeSegment;
use crate::dhan_api::instruments::spot::SpotInstrument;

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
    pub(super) fn mark(self, stamp: Stamp) -> Self {
        Self { stamp: Some(stamp) }
    }

    pub(crate) fn is_live(self, generation: u32) -> bool {
        self.stamp
            .is_some_and(|stamp| stamp.generation == generation)
    }

    pub(crate) fn ever_received(self) -> bool {
        self.stamp.is_some()
    }

    pub(super) fn counted_in(self, generation: u32, second: u64) -> bool {
        self.stamp.is_some_and(|stamp| {
            stamp.generation == generation && stamp.monotonic_us / 1_000_000 == second
        })
    }

    pub(super) fn observed_at(self, generation: u32) -> Option<u64> {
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
    pub(super) fn seeded(
        instrument: &SpotInstrument,
        security_id: i32,
        price_units: Option<i64>,
    ) -> Self {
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

    pub(super) fn updated(self, payload: &Payload, stamp: Stamp) -> Self {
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
    pub(crate) book_revision: u64,
    pub(crate) quote_at: Freshness,
    pub(crate) depth_at: Freshness,
    pub(crate) supplemental_at: Freshness,
    pub(crate) last_update_at: Freshness,
    pub(crate) sweep: u32,
}

impl ContractState {
    pub(super) fn empty(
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
            book_revision: 0,
            quote_at: Freshness::default(),
            depth_at: Freshness::default(),
            supplemental_at: Freshness::default(),
            last_update_at: Freshness::default(),
            sweep: 0,
        }
    }

    pub(super) fn updated(self, payload: &Payload, stamp: Stamp) -> Self {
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
                quote: self.quote.carried_into(*quote),
                quote_at: self.quote_at.mark(stamp),
                ..self
            },
            Payload::Full(book) => Self {
                quote: self.quote.carried_into(book.quote),
                open_interest: book.open_interest,
                depth: book.depth,
                book_revision: self.book_revision.wrapping_add(1),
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
    pub(super) fn side(&self, option_type: OptionType) -> &ContractState {
        match option_type {
            OptionType::Call => &self.call,
            OptionType::Put => &self.put,
        }
    }

    pub(super) fn side_mut(&mut self, option_type: OptionType) -> &mut ContractState {
        match option_type {
            OptionType::Call => &mut self.call,
            OptionType::Put => &mut self.put,
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct UnderlyingState {
    pub(crate) key: UnderlyingKey,
    pub(crate) symbol: Arc<str>,
    pub(crate) expiry: Arc<str>,
    pub(crate) kind: ChainKind,
    pub(crate) lot_size: u32,
    pub(crate) strike_step_units: i64,
    pub(crate) subscribed_atm_units: Option<i64>,
    pub(crate) contract_base: usize,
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
                &self.expiry
            },
            self.lot_size,
            rupees(Some(self.strike_step_units)),
            rupees(self.subscribed_atm_units),
            self.strikes.len(),
            self.spot.describe(now_us, generation)
        )
    }
}
