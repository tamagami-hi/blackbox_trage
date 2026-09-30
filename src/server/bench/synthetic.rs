use std::collections::BTreeMap;

use anyhow::{Context, Result, bail};

use crate::box_arbitrage::universe::fit::{Planned, plan_band};
use crate::box_arbitrage::universe::{Catalog, build_catalog};
use crate::control::profiles::Profile;
use crate::dhan::instruments::master::{
    ChainKind, InstrumentMaster, OptionContract, OptionType, SpotKind, SpotRow, security_id_of,
    to_strike_units,
};
use crate::dhan::instruments::segments::ExchangeSegment;
use crate::market::calendar::Holidays;
use crate::market_data::MarketState;
use crate::market_data::spots::{SpotKey, Spots};

pub(super) const UNDERLYINGS: usize = 218;
pub(super) const PACKETS_PER_FRAME: usize = 4;
pub(super) const MISPRICED_EVERY: usize = 50;
const INDICES: usize = 5;
const STRIKES: usize = 21;
const MIDDLE_STEP: usize = STRIKES / 2;
const FIRST_STRIKE: i64 = 20_000;
const STRIKE_STEP: i64 = 100;
const LOT_SIZE: u32 = 75;
const FIRST_OPTION_ID: usize = 100_000;
const FIRST_SPOT_ID: usize = 900_000;
const AS_OF: &str = "2026-09-30";
const EXPIRY: &str = "2026-10-27";
const MISPRICING_RUPEES: f32 = 40.0;
const LEVEL_QUANTITY: i32 = 1_000;
const FULL_CODE: u8 = 8;
const FULL_BYTES: i16 = 162;
const NSE_FNO_CODE: u8 = 2;

pub(super) struct Universe {
    pub(super) market: MarketState,
    pub(super) spots: Spots,
    pub(super) frames: Vec<Vec<u8>>,
    pub(super) sweep: usize,
    pub(super) legs: usize,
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

fn middle_units() -> i64 {
    to_strike_units(strike_of(MIDDLE_STEP) as f64)
}

fn market_of(catalog: &Catalog) -> Result<MarketState> {
    let spot_units = catalog
        .spots
        .keys()
        .map(|key| (key.clone(), middle_units()))
        .collect::<BTreeMap<_, _>>();
    match plan_band(catalog, &spot_units) {
        Planned::Fits(market, _) => Ok(*market),
        Planned::Narrowed { .. } | Planned::Over { .. } => {
            bail!("the synthetic universe does not fit one connection at ATM ±5")
        }
    }
}

fn spots_of(catalog: &Catalog) -> Spots {
    let prices = catalog
        .spots
        .values()
        .filter_map(|instrument| {
            Some((
                SpotKey {
                    segment: instrument.segment,
                    security_id: security_id_of(&instrument.security_id)?,
                },
                middle_units(),
            ))
        })
        .collect::<Vec<_>>();
    Spots::from_prices(
        prices,
        tokio::time::Instant::now(),
        crate::server::state::now_millis(),
    )
}

fn mid_rupees(security_id: i32) -> Option<f32> {
    let offset = usize::try_from(security_id)
        .ok()?
        .checked_sub(FIRST_OPTION_ID)?;
    let (pair, put) = (offset / 2, offset % 2 == 1);
    let (chain, step) = (pair / STRIKES, pair % STRIKES);
    let rungs = step as f32 * 50.0;
    if !put {
        return Some(1_200.0 - rungs);
    }
    let mispriced = chain % MISPRICED_EVERY == 0 && step == MIDDLE_STEP + 1;
    Some(200.0 + rungs - if mispriced { MISPRICING_RUPEES } else { 0.0 })
}

fn full_packet(bytes: &mut Vec<u8>, security_id: i32, mid: f32, quantity: i32) {
    bytes.push(FULL_CODE);
    bytes.extend_from_slice(&FULL_BYTES.to_le_bytes());
    bytes.push(NSE_FNO_CODE);
    bytes.extend_from_slice(&security_id.to_le_bytes());
    bytes.extend_from_slice(&mid.to_le_bytes());
    bytes.extend_from_slice(&75u16.to_le_bytes());
    bytes.extend_from_slice(&0i32.to_le_bytes());
    bytes.extend_from_slice(&mid.to_le_bytes());
    for count in [10_000i32, quantity, quantity, 5_000, 6_000, 4_000] {
        bytes.extend_from_slice(&count.to_le_bytes());
    }
    for _ in 0..4 {
        bytes.extend_from_slice(&mid.to_le_bytes());
    }
    for level in 0..5u8 {
        let step = f32::from(level) * 0.05;
        bytes.extend_from_slice(&quantity.to_le_bytes());
        bytes.extend_from_slice(&quantity.to_le_bytes());
        bytes.extend_from_slice(&5u16.to_le_bytes());
        bytes.extend_from_slice(&5u16.to_le_bytes());
        bytes.extend_from_slice(&(mid - 0.5 - step).to_le_bytes());
        bytes.extend_from_slice(&(mid + 0.5 + step).to_le_bytes());
    }
}

fn frames_of(legs: &[(i32, f32)]) -> Vec<Vec<u8>> {
    let mut frames = Vec::new();
    for quantity in [LEVEL_QUANTITY, LEVEL_QUANTITY + 1] {
        for chunk in legs.chunks(PACKETS_PER_FRAME) {
            let mut frame = Vec::with_capacity(chunk.len() * FULL_BYTES as usize);
            for (security_id, mid) in chunk {
                full_packet(&mut frame, *security_id, *mid, quantity);
            }
            frames.push(frame);
        }
    }
    frames
}

fn profile() -> Result<Profile> {
    serde_json::from_value(serde_json::json!({
        "selector": { "band": "one", "refresh_ms": 1_000, "min_days_to_expiry": 1 },
        "margin": {
            "entered_budget_paise": 100_000_000_000_i64,
            "authoritative_source": "entered_budget",
            "increase_with_realised_profit": false,
            "decrease_with_realised_loss": false,
            "refresh_seconds": 0,
            "pad_percent": 100,
        },
        "watcher": {
            "heartbeat_ms": 50,
            "entry_gate_paise": 120_000,
            "safety_buffer_paise": 15_000,
            "entry_slippage_paise": 25_000,
            "exit_slippage_paise": 25_000,
            "long_boxes": true,
            "short_boxes": true,
            "duplication": "highest_expected_net",
            "quantity_aware": true,
            "depth_pad_percent": 10,
        },
        "execution": {
            "box_versus_broker_delta": false,
            "lot_multiplier": 1,
            "carry_overnight": false,
            "close_by_ist_minute": 1_439,
            "entries_stop_ist_minute": 1_439,
            "confirmation_poll_percent": 80,
            "rewind_percent": 10,
            "order_stream_tail_ms": 30_000,
            "retry_percent": 90,
            "retry_attempts": 1,
            "buy_first_dispatch": true,
            "leg_gap_ms": 0,
            "order_type": "limit",
            "aggressive_limit_ticks": 0,
            "validity": "day",
            "product": "margin",
        },
        "exits": {
            "convergence_floor_paise": 20_000,
            "convergence_percent": 20,
            "profit_capture_percent": 75,
            "minimum_capture_percent": 75,
            "minimum_exit_net_paise": 60_000,
            "floor": "realisable_net",
            "expiry_safety_minutes": 45,
            "minimum_hold_ms": 2_000,
        },
    }))
    .context("the bench profile does not read as a profile")
}

impl Universe {
    pub(super) fn build() -> Result<Self> {
        let master = master();
        let catalog = build_catalog(&master, AS_OF, 1, &Holidays::none())
            .context("the synthetic master makes no catalog")?;
        let market = market_of(&catalog)?;
        let legs: Vec<(i32, f32)> = market
            .option_subscriptions()
            .iter()
            .filter_map(|leg| {
                let id = security_id_of(&leg.security_id)?;
                Some((id, mid_rupees(id)?))
            })
            .collect();
        let frames = frames_of(&legs);
        Ok(Self {
            spots: spots_of(&catalog),
            sweep: frames.len() / 2,
            legs: legs.len(),
            frames,
            market,
            profile: profile()?,
        })
    }
}
