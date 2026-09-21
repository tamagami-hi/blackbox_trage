use std::collections::BTreeMap;

use super::master::{ChainKind, InstrumentMaster, OptionType, UnderlyingKey};
use super::segments::ExchangeSegment;
use super::spot::SpotInstrument;
#[cfg(test)]
use super::subscription::Subscription;

pub(crate) const STRIKES_PER_SIDE: usize = 5;

#[derive(Clone, Debug, Eq, PartialEq)]
struct Pair {
    call: String,
    put: String,
}

#[derive(Clone, Debug)]
pub(crate) struct Ladder {
    pub(crate) segment: ExchangeSegment,
    pub(crate) expiry: String,
    pub(crate) kind: ChainKind,
    pub(crate) lot_size: u32,
    pub(crate) step_units: i64,
    strikes: Vec<i64>,
    pairs: BTreeMap<i64, Pair>,
}

impl Ladder {
    pub(crate) fn strikes(&self) -> &[i64] {
        &self.strikes
    }

    pub(crate) fn pair_at(&self, strike: i64) -> Option<(&str, &str)> {
        self.pairs
            .get(&strike)
            .map(|pair| (pair.call.as_str(), pair.put.as_str()))
    }

    pub(crate) fn planned_legs(&self, per_side: usize) -> usize {
        (per_side * 2 + 1).min(self.strikes.len()) * 2
    }

    #[cfg(test)]
    pub(crate) fn atm(&self, spot_units: i64) -> Option<i64> {
        self.strikes
            .iter()
            .copied()
            .min_by_key(|strike| ((strike - spot_units).abs(), *strike))
    }

    #[cfg(test)]
    pub(crate) fn band(&self, spot_units: i64, per_side: usize) -> Vec<i64> {
        let Some(atm) = self.atm(spot_units) else {
            return Vec::new();
        };
        let Ok(centre) = self.strikes.binary_search(&atm) else {
            return Vec::new();
        };
        let first = centre.saturating_sub(per_side);
        let last = (centre + per_side).min(self.strikes.len() - 1);
        self.strikes[first..=last].to_vec()
    }

    #[cfg(test)]
    pub(crate) fn legs(&self, spot_units: i64, per_side: usize) -> Vec<Subscription> {
        let mut legs = Vec::with_capacity(per_side * 4 + 2);
        for strike in self.band(spot_units, per_side) {
            if let Some((call, put)) = self.pair_at(strike) {
                legs.push(Subscription {
                    segment: self.segment,
                    security_id: call.to_owned(),
                });
                legs.push(Subscription {
                    segment: self.segment,
                    security_id: put.to_owned(),
                });
            }
        }
        legs
    }
}

fn modal_gap(strikes: &[i64]) -> i64 {
    let mut counts: BTreeMap<i64, usize> = BTreeMap::new();
    for window in strikes.windows(2) {
        let gap = window[1] - window[0];
        if gap > 0 {
            *counts.entry(gap).or_insert(0) += 1;
        }
    }
    counts
        .into_iter()
        .max_by_key(|(gap, count)| (*count, -*gap))
        .map_or(0, |(gap, _)| gap)
}

fn on_scheme(strikes: Vec<i64>, step: i64) -> Vec<i64> {
    if step <= 0 {
        return strikes;
    }
    let mut classes: BTreeMap<i64, Vec<i64>> = BTreeMap::new();
    for strike in strikes {
        classes
            .entry(strike.rem_euclid(step))
            .or_default()
            .push(strike);
    }
    classes
        .into_iter()
        .max_by_key(|(remainder, members)| (members.len(), -*remainder))
        .map_or_else(Vec::new, |(_, members)| members)
}

fn ladder_of(contracts: &[&super::master::OptionContract]) -> Option<Ladder> {
    let first = contracts.first()?;

    let mut calls: BTreeMap<i64, String> = BTreeMap::new();
    let mut puts: BTreeMap<i64, String> = BTreeMap::new();
    for contract in contracts {
        let side = match contract.option_type {
            OptionType::Call => &mut calls,
            OptionType::Put => &mut puts,
        };
        side.entry(contract.strike_units)
            .or_insert_with(|| contract.security_id.clone());
    }

    let paired: Vec<i64> = calls
        .keys()
        .copied()
        .filter(|strike| puts.contains_key(strike))
        .collect();
    if paired.is_empty() {
        return None;
    }

    let step = modal_gap(&paired);
    let strikes = on_scheme(paired, step);
    if strikes.is_empty() {
        return None;
    }

    let pairs = strikes
        .iter()
        .filter_map(|strike| {
            let call = calls.get(strike)?.clone();
            let put = puts.get(strike)?.clone();
            Some((*strike, Pair { call, put }))
        })
        .collect();

    Some(Ladder {
        segment: first.segment,
        expiry: first.expiry.clone(),
        kind: first.kind,
        lot_size: first.lot_size,
        step_units: step,
        strikes,
        pairs,
    })
}

pub(crate) fn ladders(
    master: &InstrumentMaster,
    as_of: &str,
    resolved: &BTreeMap<UnderlyingKey, SpotInstrument>,
    front: &BTreeMap<UnderlyingKey, String>,
) -> BTreeMap<UnderlyingKey, Ladder> {
    let mut grouped: BTreeMap<UnderlyingKey, Vec<&super::master::OptionContract>> = BTreeMap::new();
    for contract in &master.options {
        if contract.expiry.as_str() < as_of {
            continue;
        }
        let key = UnderlyingKey::new(contract.segment, contract.underlying_symbol.as_str());
        if !resolved.contains_key(&key) {
            continue;
        }
        if front.get(&key).map(String::as_str) != Some(contract.expiry.as_str()) {
            continue;
        }
        grouped.entry(key).or_default().push(contract);
    }

    grouped
        .into_iter()
        .filter_map(|(key, contracts)| ladder_of(&contracts).map(|ladder| (key, ladder)))
        .collect()
}

#[cfg(test)]
#[derive(Clone, Debug, Default)]
pub(crate) struct BandReport {
    pub(crate) chains: usize,
    pub(crate) priced: usize,
    pub(crate) legs: usize,
    pub(crate) unpriced: Vec<UnderlyingKey>,
    pub(crate) short: Vec<(UnderlyingKey, usize)>,
}

#[cfg(test)]
pub(crate) fn option_universe(
    ladders: &BTreeMap<UnderlyingKey, Ladder>,
    spot_units: &BTreeMap<UnderlyingKey, i64>,
    per_side: usize,
) -> (Vec<Subscription>, BandReport) {
    let full = per_side * 2 + 1;
    let mut report = BandReport {
        chains: ladders.len(),
        ..BandReport::default()
    };
    let mut instruments = Vec::new();

    for (key, ladder) in ladders {
        let Some(spot) = spot_units.get(key).copied() else {
            report.unpriced.push(key.clone());
            continue;
        };
        report.priced += 1;
        let taken = ladder.band(spot, per_side).len();
        if taken < full {
            report.short.push((key.clone(), taken));
        }
        instruments.extend(ladder.legs(spot, per_side));
    }

    report.legs = instruments.len();
    (instruments, report)
}

#[cfg(test)]
#[path = "../../../tests/dhan_api/instruments/band.rs"]
mod tests;
