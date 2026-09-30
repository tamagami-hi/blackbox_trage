use std::collections::BTreeMap;

use crate::box_arbitrage::universe::Catalog;
use crate::dhan::instruments::master::{UnderlyingKey, security_id_of};

pub(super) const PACKETS_PER_FRAME: usize = 4;
pub(super) const MISPRICED_EVERY: usize = 50;
const BAND_STEPS: i64 = 5;
const FLOOR_PAISE: i64 = 1_000;
const GROSS_PER_LOT_PAISE: i64 = 300_000;
const MISPRICING_CAP_PERCENT: i64 = 80;
const TICK_PAISE: i64 = 5;
const HALF_SPREAD_PAISE: i64 = 50;
const LEVEL_STEP_PAISE: i64 = 5;
const LEVEL_QUANTITY: i64 = 1_000;
const UNITS_PER_PAISE: i64 = 1_000;
const FULL_CODE: u8 = 8;
const FULL_BYTES: i16 = 162;
const NSE_FNO_CODE: u8 = 2;

#[derive(Clone, Copy, Debug)]
pub(super) struct Leg {
    security_id: i32,
    mid_paise: i64,
    quantity: i32,
}

fn on_tick(paise: i64) -> i64 {
    paise - paise.rem_euclid(TICK_PAISE)
}

fn rupees(paise: i64) -> f32 {
    paise as f32 / 100.0
}

pub(super) fn priced(
    catalog: &Catalog,
    spot_units: &BTreeMap<UnderlyingKey, i64>,
    subscribed: &[i32],
) -> Vec<Leg> {
    let mut quotes: BTreeMap<i32, Leg> = BTreeMap::new();
    for (chain, (key, ladder)) in catalog.ladders.iter().enumerate() {
        let (Some(&spot), true) = (spot_units.get(key), ladder.step_units > 0) else {
            continue;
        };
        let half = on_tick(ladder.step_units / UNITS_PER_PAISE / 2).max(TICK_PAISE);
        let quantity =
            i32::try_from(LEVEL_QUANTITY.max(i64::from(ladder.lot_size) * 2)).unwrap_or(i32::MAX);
        let lot = i64::from(ladder.lot_size.max(1));
        let mispricing = on_tick(
            (GROSS_PER_LOT_PAISE / lot)
                .min(ladder.step_units / UNITS_PER_PAISE * MISPRICING_CAP_PERCENT / 100),
        );
        for strike in ladder.band(spot, BAND_STEPS as usize) {
            let Some((call, put)) = ladder.pair_at(strike) else {
                continue;
            };
            let steps = (strike - spot) / ladder.step_units;
            let call_paise = FLOOR_PAISE + (BAND_STEPS + 1 - steps) * half;
            let mut put_paise = FLOOR_PAISE + (BAND_STEPS + 1 + steps) * half;
            if chain % MISPRICED_EVERY == 0 && steps == 1 {
                put_paise -= mispricing;
            }
            for (id, mid_paise) in [(call, call_paise), (put, put_paise)] {
                if let Some(security_id) = security_id_of(id) {
                    quotes.insert(
                        security_id,
                        Leg {
                            security_id,
                            mid_paise,
                            quantity,
                        },
                    );
                }
            }
        }
    }
    subscribed
        .iter()
        .filter_map(|id| quotes.get(id).copied())
        .collect()
}

fn full_packet(bytes: &mut Vec<u8>, leg: Leg, extra: i32) {
    let mid = rupees(leg.mid_paise);
    let quantity = leg.quantity.saturating_add(extra);
    bytes.push(FULL_CODE);
    bytes.extend_from_slice(&FULL_BYTES.to_le_bytes());
    bytes.push(NSE_FNO_CODE);
    bytes.extend_from_slice(&leg.security_id.to_le_bytes());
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
    for level in 0..5i64 {
        let away = HALF_SPREAD_PAISE + level * LEVEL_STEP_PAISE;
        bytes.extend_from_slice(&quantity.to_le_bytes());
        bytes.extend_from_slice(&quantity.to_le_bytes());
        bytes.extend_from_slice(&5u16.to_le_bytes());
        bytes.extend_from_slice(&5u16.to_le_bytes());
        bytes.extend_from_slice(&rupees(leg.mid_paise - away).to_le_bytes());
        bytes.extend_from_slice(&rupees(leg.mid_paise + away).to_le_bytes());
    }
}

pub(super) fn frames_of(legs: &[Leg]) -> Vec<Vec<u8>> {
    let mut frames = Vec::new();
    for extra in [0, 1] {
        for chunk in legs.chunks(PACKETS_PER_FRAME) {
            let mut frame = Vec::with_capacity(chunk.len() * FULL_BYTES as usize);
            for leg in chunk {
                full_packet(&mut frame, *leg, extra);
            }
            frames.push(frame);
        }
    }
    frames
}
