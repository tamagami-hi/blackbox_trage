use std::collections::BTreeMap;

use super::master::{ChainKind, InstrumentMaster, SpotKind, SpotRow, UnderlyingKey};
use super::segments::{ExchangeSegment, exchange_id_of};

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct SpotInstrument {
    pub(crate) segment: ExchangeSegment,
    pub(crate) security_id: String,
    pub(crate) kind: SpotKind,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct SpotResolution {
    pub(crate) resolved: BTreeMap<UnderlyingKey, SpotInstrument>,
    pub(crate) unresolved: Vec<UnderlyingKey>,
}

pub(crate) fn resolve_spots<'a>(
    master: &InstrumentMaster,
    underlyings: impl IntoIterator<Item = (&'a UnderlyingKey, ChainKind, &'a str)>,
) -> SpotResolution {
    let mut resolution = SpotResolution::default();

    for (key, kind, underlying_security_id) in underlyings {
        match resolve_one(master, key, kind, underlying_security_id) {
            Some(spot) => {
                resolution.resolved.insert(key.clone(), spot);
            }
            None => resolution.unresolved.push(key.clone()),
        }
    }
    resolution
}

fn resolve_one(
    master: &InstrumentMaster,
    key: &UnderlyingKey,
    kind: ChainKind,
    underlying_security_id: &str,
) -> Option<SpotInstrument> {
    let exchange_id = exchange_id_of(key.segment).ok()?;
    let wanted = normalize_symbol(&key.symbol);

    let matches_kind = |row: &SpotRow| {
        row.exchange_id == exchange_id
            && match kind {
                ChainKind::Stock => row.kind == SpotKind::Equity,
                ChainKind::Index => row.kind == SpotKind::Index,
            }
    };

    let matched = (kind == ChainKind::Stock && !underlying_security_id.is_empty())
        .then(|| {
            master
                .spots
                .iter()
                .find(|row| matches_kind(row) && row.security_id == underlying_security_id)
        })
        .flatten();
    if let Some(row) = matched {
        return Some(spot_of(row));
    }
    let mut fallback: Option<&SpotRow> = None;
    for row in master.spots.iter().filter(|row| matches_kind(row)) {
        if !(row.underlying_symbol == key.symbol || symbol_matches(&wanted, row)) {
            continue;
        }
        if is_tradeable_series(row) {
            return Some(spot_of(row));
        }
        if fallback.is_none() {
            fallback = Some(row);
        }
    }
    fallback.map(spot_of)
}

fn is_tradeable_series(row: &SpotRow) -> bool {
    row.kind == SpotKind::Index || row.series.is_empty() || row.series.eq_ignore_ascii_case("EQ")
}

fn spot_of(row: &SpotRow) -> SpotInstrument {
    SpotInstrument {
        segment: row.segment,
        security_id: row.security_id.clone(),
        kind: row.kind,
    }
}

fn symbol_matches(wanted: &str, row: &SpotRow) -> bool {
    normalize_symbol(&row.underlying_symbol) == wanted
        || (row.kind == SpotKind::Index && normalize_symbol(&row.symbol_name) == wanted)
}

fn normalize_symbol(value: &str) -> String {
    value
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|character| character.to_ascii_uppercase())
        .collect()
}
