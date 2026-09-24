use std::collections::{BTreeMap, BTreeSet};

use anyhow::{Result, bail};

use super::band;
use super::master::{
    ChainKind, InstrumentMaster, OptionContract, SpotKind, UnderlyingKey, security_id_of,
};
use super::segments::ExchangeSegment;
use super::spot::{SpotInstrument, resolve_spots};
use crate::market::calendar::{self, Holidays};
use crate::market::clock;

pub(crate) const MAX_PER_MESSAGE: usize = 100;
pub(crate) const MAX_PER_CONNECTION: usize = 5_000;
pub(crate) const MAX_CONNECTIONS: usize = 5;
pub(crate) const MAX_INSTRUMENTS: usize = MAX_PER_CONNECTION * MAX_CONNECTIONS;

const SUBSCRIBED_SEGMENTS: &[ExchangeSegment] = &[ExchangeSegment::NseFno];
const EXCLUDED_UNDERLYINGS: &[&str] = &["NIFTYFPI"];

fn is_subscribed_segment(segment: ExchangeSegment) -> bool {
    SUBSCRIBED_SEGMENTS.contains(&segment)
}

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub(crate) struct Subscription {
    pub(crate) segment: ExchangeSegment,
    pub(crate) security_id: String,
}

#[derive(Clone, Debug)]
pub(crate) struct Pool {
    pub(crate) label: &'static str,
    pub(crate) instruments: Vec<Subscription>,
}

impl Pool {
    pub(crate) fn len(&self) -> usize {
        self.instruments.len()
    }

    pub(crate) fn messages(&self) -> std::slice::Chunks<'_, Subscription> {
        self.instruments.chunks(MAX_PER_MESSAGE)
    }

    pub(crate) fn message_count(&self) -> usize {
        self.instruments.len().div_ceil(MAX_PER_MESSAGE)
    }

    pub(crate) fn connections_required(&self) -> usize {
        self.instruments.len().div_ceil(MAX_PER_CONNECTION)
    }
}

#[derive(Clone, Debug)]
pub(crate) struct CatalogReport {
    pub(crate) as_of: String,
    pub(crate) index_underlyings: usize,
    pub(crate) stock_underlyings: usize,
    pub(crate) spot_index: usize,
    pub(crate) spot_equity: usize,
    pub(crate) unresolved: Vec<UnderlyingKey>,
    pub(crate) band_chains: usize,
    pub(crate) band_legs: usize,
    pub(crate) inconsistent_ladders: usize,
    pub(crate) earliest_expiry: String,
    pub(crate) min_days_to_expiry: u32,
    pub(crate) held_missing: Vec<i32>,
    pub(crate) held_expired: Vec<i32>,
}

#[derive(Clone, Debug)]
pub(crate) struct Catalog {
    pub(crate) spot: Pool,
    pub(crate) spots: BTreeMap<UnderlyingKey, SpotInstrument>,
    pub(crate) ladders: BTreeMap<UnderlyingKey, band::Ladder>,
    pub(crate) held: Vec<OptionContract>,
    pub(crate) report: CatalogReport,
}

impl Catalog {
    pub(crate) fn retaining(
        mut self,
        master: &InstrumentMaster,
        held: &BTreeMap<i32, String>,
    ) -> Self {
        self.held = master
            .options
            .iter()
            .filter(|contract| is_subscribed_segment(contract.segment))
            .filter(|contract| {
                security_id_of(&contract.security_id).is_some_and(|id| held.contains_key(&id))
            })
            .cloned()
            .collect();
        let found: BTreeSet<i32> = self
            .held
            .iter()
            .filter_map(|contract| security_id_of(&contract.security_id))
            .collect();
        let as_of = self.report.as_of.clone();
        let unfound = held.iter().filter(|(id, _)| !found.contains(*id));
        self.report.held_expired = unfound
            .clone()
            .filter(|(_, expiry)| expiry.as_str() < as_of.as_str())
            .map(|(id, _)| *id)
            .collect();
        self.report.held_missing = unfound
            .filter(|(_, expiry)| expiry.as_str() >= as_of.as_str())
            .map(|(id, _)| *id)
            .collect();
        self
    }

    pub(crate) fn planned_total(&self) -> usize {
        self.spot.len() + self.report.band_legs
    }

    pub(crate) fn planned_messages(&self) -> usize {
        self.spot.message_count() + self.report.band_legs.div_ceil(MAX_PER_MESSAGE)
    }

    pub(crate) fn planned_connections(&self) -> usize {
        self.planned_total().div_ceil(MAX_PER_CONNECTION)
    }
}

pub(crate) fn earliest_expiry(
    as_of: &str,
    trading_days: u32,
    holidays: &Holidays,
) -> Result<String> {
    let today = clock::day_number_of(as_of)?;
    let day = (0..trading_days).fold(today, |day, _| calendar::next_trading_day(day, holidays));
    Ok(clock::iso_date(day))
}

pub(crate) fn build_catalog(
    master: &InstrumentMaster,
    as_of: &str,
    trading_days: u32,
    holidays: &Holidays,
) -> Result<Catalog> {
    let earliest = earliest_expiry(as_of, trading_days, holidays)?;
    let kinds = live_underlyings(master, &earliest);
    if kinds.is_empty() {
        bail!(
            "no option underlyings expiring on or after {earliest} in the instrument master as \
             of {as_of}"
        );
    }

    let resolution = resolve_spots(
        master,
        kinds
            .iter()
            .map(|(key, (kind, underlying))| (key, *kind, underlying.as_str())),
    );

    let index_underlyings = resolution
        .resolved
        .keys()
        .filter(|key| kinds.get(*key).map(|(kind, _)| *kind) == Some(ChainKind::Index))
        .count();
    let stock_underlyings = resolution.resolved.len() - index_underlyings;

    let mut spot_index = 0;
    let mut spot_equity = 0;
    let mut spot_seen: BTreeSet<Subscription> = BTreeSet::new();
    for instrument in resolution.resolved.values() {
        let subscription = Subscription {
            segment: instrument.segment,
            security_id: instrument.security_id.clone(),
        };
        if spot_seen.insert(subscription) {
            match instrument.kind {
                SpotKind::Index => spot_index += 1,
                SpotKind::Equity => spot_equity += 1,
            }
        }
    }

    let front = front_expiries(master, &earliest);
    let (ladders, inconsistent_ladders) =
        band::ladders(master, &earliest, &resolution.resolved, &front);
    let band_chains = ladders.len();
    let band_legs: usize = ladders
        .values()
        .map(|ladder| ladder.planned_legs(band::STRIKES_PER_SIDE))
        .sum();

    let catalog = Catalog {
        spot: Pool {
            label: "spot",
            instruments: spot_seen.into_iter().collect(),
        },
        spots: resolution.resolved,
        ladders,
        held: Vec::new(),
        report: CatalogReport {
            as_of: as_of.to_owned(),
            index_underlyings,
            stock_underlyings,
            spot_index,
            spot_equity,
            unresolved: resolution.unresolved,
            band_chains,
            band_legs,
            inconsistent_ladders,
            earliest_expiry: earliest,
            min_days_to_expiry: trading_days,
            held_missing: Vec::new(),
            held_expired: Vec::new(),
        },
    };

    if catalog.planned_total() > MAX_INSTRUMENTS {
        bail!(
            "the planned universe holds {} instruments, above the {} ceiling ({} connections x {})",
            catalog.planned_total(),
            MAX_INSTRUMENTS,
            MAX_CONNECTIONS,
            MAX_PER_CONNECTION
        );
    }
    Ok(catalog)
}

fn live_underlyings(
    master: &InstrumentMaster,
    earliest_expiry: &str,
) -> BTreeMap<UnderlyingKey, (ChainKind, String)> {
    let mut kinds = BTreeMap::new();
    for contract in &master.options {
        if contract.expiry.as_str() < earliest_expiry
            || !is_subscribed_segment(contract.segment)
            || is_excluded(&contract.underlying_symbol)
        {
            continue;
        }
        let key = UnderlyingKey::new(contract.segment, contract.underlying_symbol.as_str());
        kinds.insert(
            key,
            (contract.kind, contract.underlying_security_id.clone()),
        );
    }
    kinds
}

fn is_excluded(underlying_symbol: &str) -> bool {
    EXCLUDED_UNDERLYINGS
        .iter()
        .any(|excluded| underlying_symbol.eq_ignore_ascii_case(excluded))
}

pub(crate) fn front_expiries(
    master: &InstrumentMaster,
    earliest_expiry: &str,
) -> BTreeMap<UnderlyingKey, String> {
    let mut front: BTreeMap<UnderlyingKey, String> = BTreeMap::new();
    for contract in &master.options {
        if contract.expiry.as_str() < earliest_expiry
            || !is_subscribed_segment(contract.segment)
            || is_excluded(&contract.underlying_symbol)
        {
            continue;
        }
        let key = UnderlyingKey::new(contract.segment, contract.underlying_symbol.as_str());
        match front.get(&key) {
            Some(current) if current.as_str() <= contract.expiry.as_str() => {}
            _ => {
                front.insert(key, contract.expiry.clone());
            }
        }
    }
    front
}

#[cfg(test)]
#[path = "../../../tests/dhan_api/instruments/subscription.rs"]
mod tests;
