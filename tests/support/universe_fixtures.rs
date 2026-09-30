use std::collections::BTreeMap;

use crate::box_arbitrage::universe::{Catalog, build_catalog};
use crate::dhan::dhan_rest_polls::Prices;
use crate::dhan::instruments::master::{
    ChainKind, InstrumentMaster, OptionContract, OptionType, SpotKind, SpotRow, UnderlyingKey,
    to_strike_units,
};
use crate::dhan::instruments::segments::ExchangeSegment;
use crate::dhan::instruments::subscription::Subscription;
use crate::market::calendar::Holidays;

pub(crate) const AS_OF: &str = "2026-09-30";
const EXPIRY: &str = "2026-10-27";
const INDICES: usize = 5;
const STRIKES_PER_CHAIN: usize = 21;
const FIRST_STRIKE: i64 = 1_000;
const STRIKE_STEP: i64 = 10;
const MIDDLE_STRIKE: i64 = FIRST_STRIKE + STRIKE_STEP * (STRIKES_PER_CHAIN as i64 / 2);

fn is_index(chain: usize) -> bool {
    chain < INDICES
}

fn symbol_of(chain: usize) -> String {
    if is_index(chain) {
        format!("IDX{chain:03}")
    } else {
        format!("STK{chain:03}")
    }
}

fn option(
    chain: usize,
    strike: i64,
    option_type: OptionType,
    security_id: usize,
) -> OptionContract {
    OptionContract {
        segment: ExchangeSegment::NseFno,
        security_id: security_id.to_string(),
        underlying_symbol: symbol_of(chain),
        underlying_security_id: String::new(),
        expiry: EXPIRY.into(),
        strike_units: to_strike_units(strike as f64),
        option_type,
        lot_size: 50,
        tick_size_units: 5_000,
        freeze_quantity: 100_000,
        kind: if is_index(chain) {
            ChainKind::Index
        } else {
            ChainKind::Stock
        },
    }
}

fn spot(chain: usize) -> SpotRow {
    let (segment, series, kind) = if is_index(chain) {
        (ExchangeSegment::IdxI, "", SpotKind::Index)
    } else {
        (ExchangeSegment::NseEq, "EQ", SpotKind::Equity)
    };
    SpotRow {
        segment,
        security_id: (900_000 + chain).to_string(),
        exchange_id: "NSE".into(),
        underlying_symbol: symbol_of(chain),
        symbol_name: symbol_of(chain),
        series: series.into(),
        kind,
    }
}

pub(crate) fn master(chains: usize) -> InstrumentMaster {
    let mut options = Vec::with_capacity(chains * STRIKES_PER_CHAIN * 2);
    for chain in 0..chains {
        for step in 0..STRIKES_PER_CHAIN {
            let strike = FIRST_STRIKE + STRIKE_STEP * step as i64;
            let id = 100_000 + (chain * STRIKES_PER_CHAIN + step) * 2;
            options.push(option(chain, strike, OptionType::Call, id));
            options.push(option(chain, strike, OptionType::Put, id + 1));
        }
    }
    InstrumentMaster {
        options,
        spots: (0..chains).map(spot).collect(),
        report: Default::default(),
    }
}

pub(crate) fn catalog(chains: usize) -> Catalog {
    build_catalog(&master(chains), AS_OF, 1, &Holidays::none())
        .expect("paired chains with a spot each make a catalog")
}

pub(crate) fn prices_at_the_middle_strike(catalog: &Catalog) -> Prices {
    let units: BTreeMap<Subscription, i64> = catalog
        .spot
        .instruments
        .iter()
        .map(|spot| (spot.clone(), to_strike_units(MIDDLE_STRIKE as f64)))
        .collect();
    Prices {
        requested: catalog.spot.instruments.len(),
        units,
        missing: Vec::new(),
    }
}

pub(crate) fn spots_at_the_middle_strike(catalog: &Catalog) -> BTreeMap<UnderlyingKey, i64> {
    catalog
        .spots
        .keys()
        .map(|key| (key.clone(), to_strike_units(MIDDLE_STRIKE as f64)))
        .collect()
}
