use std::collections::BTreeMap;

use crate::dhan::instruments::master::{ChainKind, InstrumentMaster, OptionType, UnderlyingKey};
use crate::dhan::instruments::segments::ExchangeSegment;
use crate::dhan::instruments::spot::SpotInstrument;

pub(crate) const STRIKES_PER_SIDE: usize = 5;
pub(crate) const FALLBACK_STRIKES_PER_SIDE: usize = 4;
pub(crate) const FALLBACK_EVIDENCE: &str = "band-4-for-the-day-when-5-overflows-operator-feed-17";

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
    pub(crate) tick_size_units: i64,
    pub(crate) freeze_quantity: u32,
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

    pub(crate) fn atm(&self, spot_units: i64) -> Option<i64> {
        self.strikes
            .iter()
            .copied()
            .min_by_key(|strike| ((strike - spot_units).abs(), *strike))
    }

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

fn ladder_of(contracts: &[&crate::dhan::instruments::master::OptionContract]) -> Option<Ladder> {
    let first = contracts.first()?;

    let lot_size = first.lot_size;
    let tick_size_units = first.tick_size_units;
    if contracts.iter().any(|contract| {
        contract.lot_size != lot_size || contract.tick_size_units != tick_size_units
    }) {
        return None;
    }
    let freeze_quantity = contracts
        .iter()
        .filter_map(|contract| (contract.freeze_quantity > 0).then_some(contract.freeze_quantity))
        .min()
        .unwrap_or(0);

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
        lot_size,
        tick_size_units,
        freeze_quantity,
        step_units: step,
        strikes,
        pairs,
    })
}

pub(crate) fn ladders(
    master: &InstrumentMaster,
    earliest_expiry: &str,
    resolved: &BTreeMap<UnderlyingKey, SpotInstrument>,
    front: &BTreeMap<UnderlyingKey, String>,
) -> (BTreeMap<UnderlyingKey, Ladder>, usize) {
    let mut grouped: BTreeMap<
        UnderlyingKey,
        Vec<&crate::dhan::instruments::master::OptionContract>,
    > = BTreeMap::new();
    for contract in &master.options {
        if contract.expiry.as_str() < earliest_expiry {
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

    let mut ladders = BTreeMap::new();
    let mut inconsistent = 0;
    for (key, contracts) in grouped {
        match ladder_of(&contracts) {
            Some(ladder) => {
                ladders.insert(key, ladder);
            }
            None => inconsistent += 1,
        }
    }
    (ladders, inconsistent)
}

#[cfg(test)]
#[path = "../../../tests/box_arbitrage/universe/band.rs"]
mod tests;
