use std::collections::BTreeMap;

use anyhow::{Context, Result, bail};

use super::frames::{frames_of, priced};
use crate::box_arbitrage::universe::fit::{Planned, plan_band};
use crate::box_arbitrage::universe::{Catalog, build_catalog};
use crate::control::profiles::Profile;
use crate::dhan::instruments::load_instrument_master;
use crate::dhan::instruments::master::{
    ChainKind, InstrumentMaster, OptionContract, OptionType, SpotKind, SpotRow, UnderlyingKey,
    security_id_of, to_strike_units,
};
use crate::dhan::instruments::segments::ExchangeSegment;
use crate::market::calendar::Holidays;
use crate::market_data::MarketState;
use crate::market_data::spots::{SpotKey, Spots};

const UNDERLYINGS: usize = 218;
const INDICES: usize = 5;
const STRIKES: usize = 21;
const FIRST_STRIKE: i64 = 20_000;
const STRIKE_STEP: i64 = 100;
const LOT_SIZE: u32 = 75;
const FIRST_OPTION_ID: usize = 100_000;
const FIRST_SPOT_ID: usize = 900_000;
const AS_OF: &str = "2026-09-30";
const EXPIRY: &str = "2026-10-27";

pub(super) struct Universe {
    pub(super) market: MarketState,
    pub(super) spots: Spots,
    pub(super) frames: Vec<Vec<u8>>,
    pub(super) sweep: usize,
    pub(super) legs: usize,
    pub(super) chains: usize,
    pub(super) expiries: BTreeMap<String, usize>,
    pub(super) source: String,
    pub(super) profile: Profile,
}

fn symbol_of(chain: usize) -> String {
    if chain < INDICES {
        format!("SYNIDX{chain:03}")
    } else {
        format!("SYNSTK{chain:03}")
    }
}

fn strike_of(step: usize) -> i64 {
    FIRST_STRIKE + STRIKE_STEP * step as i64
}

fn option(chain: usize, step: usize, option_type: OptionType) -> OptionContract {
    let put = usize::from(option_type == OptionType::Put);
    OptionContract {
        segment: ExchangeSegment::NseFno,
        security_id: (FIRST_OPTION_ID + (chain * STRIKES + step) * 2 + put).to_string(),
        underlying_symbol: symbol_of(chain),
        underlying_security_id: String::new(),
        expiry: EXPIRY.into(),
        strike_units: to_strike_units(strike_of(step) as f64),
        option_type,
        lot_size: LOT_SIZE,
        tick_size_units: 5_000,
        freeze_quantity: 100_000,
        kind: if chain < INDICES {
            ChainKind::Index
        } else {
            ChainKind::Stock
        },
    }
}

fn spot(chain: usize) -> SpotRow {
    let (segment, series, kind) = if chain < INDICES {
        (ExchangeSegment::IdxI, "", SpotKind::Index)
    } else {
        (ExchangeSegment::NseEq, "EQ", SpotKind::Equity)
    };
    SpotRow {
        segment,
        security_id: (FIRST_SPOT_ID + chain).to_string(),
        exchange_id: "NSE".into(),
        underlying_symbol: symbol_of(chain),
        symbol_name: symbol_of(chain),
        series: series.into(),
        kind,
    }
}

fn master() -> InstrumentMaster {
    let mut options = Vec::with_capacity(UNDERLYINGS * STRIKES * 2);
    for chain in 0..UNDERLYINGS {
        for step in 0..STRIKES {
            options.push(option(chain, step, OptionType::Call));
            options.push(option(chain, step, OptionType::Put));
        }
    }
    InstrumentMaster {
        options,
        spots: (0..UNDERLYINGS).map(spot).collect(),
        report: Default::default(),
    }
}

fn middles(catalog: &Catalog) -> BTreeMap<UnderlyingKey, i64> {
    catalog
        .ladders
        .iter()
        .filter_map(|(key, ladder)| {
            let strikes = ladder.strikes();
            Some((key.clone(), *strikes.get(strikes.len() / 2)?))
        })
        .collect()
}

fn market_of(catalog: &Catalog, spot_units: &BTreeMap<UnderlyingKey, i64>) -> Result<MarketState> {
    match plan_band(catalog, spot_units) {
        Planned::Fits(market, _) => Ok(*market),
        Planned::Narrowed { .. } | Planned::Over { .. } => {
            bail!("the bench universe does not fit one connection at ATM ±5")
        }
    }
}

fn spots_of(catalog: &Catalog, spot_units: &BTreeMap<UnderlyingKey, i64>) -> Spots {
    let prices = catalog
        .spots
        .iter()
        .filter_map(|(key, instrument)| {
            Some((
                SpotKey {
                    segment: instrument.segment,
                    security_id: security_id_of(&instrument.security_id)?,
                },
                *spot_units.get(key)?,
            ))
        })
        .collect::<Vec<_>>();
    Spots::from_prices(
        prices,
        tokio::time::Instant::now(),
        crate::server::state::now_millis(),
    )
}

fn master_of(path: Option<&str>) -> Result<(InstrumentMaster, String, String)> {
    match path {
        Some(path) => Ok((
            load_instrument_master(path)
                .with_context(|| format!("the instrument master at {path} does not read"))?,
            crate::market::ist_today()?,
            format!("the instrument master at {path}"),
        )),
        None => Ok((master(), AS_OF.to_owned(), "a synthetic master".to_owned())),
    }
}

impl Universe {
    pub(super) fn build(path: Option<&str>) -> Result<Self> {
        let (master, as_of, source) = master_of(path)?;
        let catalog = build_catalog(&master, &as_of, 1, &Holidays::none())
            .with_context(|| format!("{source} makes no catalog as of {as_of}"))?;
        let spot_units = middles(&catalog);
        let market = market_of(&catalog, &spot_units)?;
        let subscribed: Vec<i32> = market
            .option_subscriptions()
            .iter()
            .filter_map(|leg| security_id_of(&leg.security_id))
            .collect();
        let legs = priced(&catalog, &spot_units, &subscribed);
        let frames = frames_of(&legs);
        let mut expiries = BTreeMap::new();
        for ladder in catalog.ladders.values() {
            *expiries.entry(ladder.expiry.clone()).or_insert(0) += 1;
        }
        Ok(Self {
            spots: spots_of(&catalog, &spot_units),
            sweep: frames.len() / 2,
            legs: legs.len(),
            chains: catalog.ladders.len(),
            expiries,
            source,
            frames,
            market,
            profile: super::profile::profile()?,
        })
    }
}
