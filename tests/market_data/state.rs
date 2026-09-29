use super::*;

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::box_arbitrage::universe::band::{STRIKES_PER_SIDE, ladders};
use crate::box_arbitrage::universe::catalog::front_expiries;
use crate::dhan::feed_packets::{DepthLevel, DepthSide, decode_frame};
use crate::dhan::instruments::master::{
    ChainKind, InstrumentMaster, OptionContract, SpotKind, SpotRow, UnderlyingKey, to_price_units,
    to_strike_units,
};
use crate::dhan::instruments::segments::ExchangeSegment;
use crate::dhan::instruments::spot::resolve_spots;
use crate::market_data::contract::PriceSource;
use crate::market_data::coverage::UniverseReport;
use crate::market_data::snapshot::{ContractQuote, EvaluationSnapshot};

const AS_OF: &str = "2026-09-21";
const EXPIRY: &str = "2026-09-29";
const IDX_I: u8 = 0;
const NSE_FNO: u8 = 2;

fn contract(symbol: &str, strike: i64, option_type: OptionType, id: i32) -> OptionContract {
    OptionContract {
        segment: ExchangeSegment::NseFno,
        security_id: id.to_string(),
        underlying_symbol: symbol.to_owned(),
        underlying_security_id: String::new(),
        expiry: EXPIRY.to_owned(),
        strike_units: to_strike_units(strike as f64),
        option_type,
        lot_size: 75,
        tick_size_units: 5_000,
        freeze_quantity: 100_000,
        kind: ChainKind::Index,
    }
}

fn chain(symbol: &str, from: i64, to: i64, step: i64, base: i32) -> Vec<OptionContract> {
    let mut rows = Vec::new();
    let mut strike = from;
    let mut id = base;
    while strike <= to {
        rows.push(contract(symbol, strike, OptionType::Call, id));
        rows.push(contract(symbol, strike, OptionType::Put, id + 1));
        strike += step;
        id += 2;
    }
    rows
}

fn index_spot(symbol: &str, id: i32) -> SpotRow {
    SpotRow {
        segment: ExchangeSegment::IdxI,
        security_id: id.to_string(),
        exchange_id: "NSE".to_owned(),
        underlying_symbol: symbol.to_owned(),
        symbol_name: symbol.to_owned(),
        series: String::new(),
        kind: SpotKind::Index,
    }
}

pub(crate) struct Fixture {
    pub(crate) state: MarketState,
    report: UniverseReport,
}

pub(crate) fn fixture(prices: &[(&str, i64)]) -> Fixture {
    fixture_holding(prices, &[])
}

fn fixture_holding(prices: &[(&str, i64)], held: &[OptionContract]) -> Fixture {
    let master = InstrumentMaster {
        options: [
            chain("NIFTY", 24_000, 26_000, 100, 100_000),
            chain("BANKNIFTY", 50_000, 60_000, 500, 200_000),
        ]
        .concat(),
        spots: vec![index_spot("NIFTY", 13), index_spot("BANKNIFTY", 25)],
        report: Default::default(),
    };

    let wanted: Vec<(UnderlyingKey, ChainKind, String)> = ["NIFTY", "BANKNIFTY"]
        .iter()
        .map(|symbol| {
            (
                UnderlyingKey::new(ExchangeSegment::NseFno, *symbol),
                ChainKind::Index,
                String::new(),
            )
        })
        .collect();
    let resolution = resolve_spots(
        &master,
        wanted
            .iter()
            .map(|(key, kind, id)| (key, *kind, id.as_str())),
    );
    let front = front_expiries(&master, AS_OF);
    let (built, _) = ladders(&master, AS_OF, &resolution.resolved, &front);

    let spot_units: BTreeMap<UnderlyingKey, i64> = prices
        .iter()
        .map(|(symbol, price)| {
            (
                UnderlyingKey::new(ExchangeSegment::NseFno, *symbol),
                to_strike_units(*price as f64),
            )
        })
        .collect();

    let (state, report) = MarketState::build(
        &built,
        &resolution.resolved,
        &spot_units,
        STRIKES_PER_SIDE,
        held,
    );
    Fixture { state, report }
}

pub(crate) fn nifty_call(state: &MarketState, strike: i64) -> i32 {
    let underlying = state
        .underlyings
        .iter()
        .find(|underlying| underlying.key.symbol == "NIFTY")
        .expect("NIFTY is in the fixture");
    underlying
        .strikes
        .iter()
        .find(|pair| pair.strike_units == to_strike_units(strike as f64))
        .expect("the strike is inside the band")
        .call
        .security_id
}

fn ticker(segment: u8, security_id: i32, price: f32) -> Vec<u8> {
    let mut bytes = vec![2u8];
    bytes.extend_from_slice(&16i16.to_le_bytes());
    bytes.push(segment);
    bytes.extend_from_slice(&security_id.to_le_bytes());
    bytes.extend_from_slice(&price.to_le_bytes());
    bytes.extend_from_slice(&1_700_000_001i32.to_le_bytes());
    bytes
}

fn full(security_id: i32, last_price: f32, bid: f32, bid_quantity: i32) -> Vec<u8> {
    let mut bytes = vec![8u8];
    bytes.extend_from_slice(&162i16.to_le_bytes());
    bytes.push(NSE_FNO);
    bytes.extend_from_slice(&security_id.to_le_bytes());
    bytes.extend_from_slice(&last_price.to_le_bytes());
    bytes.extend_from_slice(&75i16.to_le_bytes());
    bytes.extend_from_slice(&1_700_000_002i32.to_le_bytes());
    bytes.extend_from_slice(&last_price.to_le_bytes());
    bytes.extend_from_slice(&500_000i32.to_le_bytes());
    bytes.extend_from_slice(&11_000i32.to_le_bytes());
    bytes.extend_from_slice(&12_000i32.to_le_bytes());
    bytes.extend_from_slice(&64_000i32.to_le_bytes());
    bytes.extend_from_slice(&70_000i32.to_le_bytes());
    bytes.extend_from_slice(&60_000i32.to_le_bytes());
    for value in [100.0f32, 101.0, 105.0, 99.0] {
        bytes.extend_from_slice(&value.to_le_bytes());
    }
    for level in 0..5i32 {
        bytes.extend_from_slice(&(bid_quantity + level * 10).to_le_bytes());
        bytes.extend_from_slice(&(bid_quantity + 5 + level * 10).to_le_bytes());
        bytes.extend_from_slice(&3i16.to_le_bytes());
        bytes.extend_from_slice(&2i16.to_le_bytes());
        bytes.extend_from_slice(&(bid - level as f32 * 0.05).to_le_bytes());
        bytes.extend_from_slice(&(bid + 0.10 + level as f32 * 0.05).to_le_bytes());
    }
    bytes
}

fn open_interest(security_id: i32, value: i32) -> Vec<u8> {
    let mut bytes = vec![5u8];
    bytes.extend_from_slice(&12i16.to_le_bytes());
    bytes.push(NSE_FNO);
    bytes.extend_from_slice(&security_id.to_le_bytes());
    bytes.extend_from_slice(&value.to_le_bytes());
    bytes
}

#[test]
fn the_band_is_eleven_strikes_and_twenty_two_legs_per_priced_chain() {
    let built = fixture(&[("NIFTY", 25_000), ("BANKNIFTY", 55_000)]);

    assert_eq!(built.report.chains, 2);
    assert_eq!(built.report.priced, 2);
    assert_eq!(built.report.legs, 44);
    assert_eq!(built.state.contracts(), 44);
    assert!(built.report.short.is_empty());
    assert!(built.report.unpriced.is_empty());
    assert_eq!(built.report.unroutable, 0);
    assert_eq!(built.report.duplicate_routes, 0);

    for underlying in &built.state.underlyings {
        assert_eq!(underlying.strikes.len(), 11, "{}", underlying.key.symbol);
        assert_eq!(&*underlying.expiry, EXPIRY);
        assert_eq!(underlying.lot_size, 75);
    }
    assert_eq!(built.state.spot_subscriptions().len(), 2);
    assert_eq!(built.state.option_subscriptions().len(), 44);
}

#[test]
fn an_unpriced_chain_keeps_its_spot_and_contributes_no_legs() {
    let built = fixture(&[("NIFTY", 25_000)]);
    let dark = UnderlyingKey::new(ExchangeSegment::NseFno, "BANKNIFTY");

    assert_eq!(built.report.priced, 1);
    assert_eq!(built.report.legs, 22);
    assert_eq!(built.report.unpriced, vec![dark]);
    assert_eq!(
        built.state.spot_subscriptions().len(),
        2,
        "an unpriced underlying still needs its spot subscribed, or its price can never arrive"
    );
    let unpriced = built
        .state
        .underlyings
        .iter()
        .find(|underlying| underlying.key.symbol == "BANKNIFTY")
        .expect("the underlying stays in the universe");
    assert!(unpriced.strikes.is_empty());
    assert_eq!(unpriced.subscribed_atm_units, None);
    assert_eq!(unpriced.spot.last_price_units, None);
}

#[test]
fn a_rest_seeded_spot_is_never_mistaken_for_a_live_feed_price() {
    let mut built = fixture(&[("NIFTY", 25_000)]);
    let generation = built.state.begin_generation();
    let nifty = &built.state.underlyings[1];

    assert_eq!(nifty.key.symbol, "NIFTY");
    assert_eq!(nifty.spot.source, PriceSource::RestSeed);
    assert_eq!(
        nifty.spot.last_price_units,
        Some(to_strike_units(25_000.0)),
        "the REST seed is the price the band was centred on and must be retained"
    );
    assert!(
        !nifty.spot.quote_at.is_live(generation),
        "a REST seed is not feed coverage and must not count as a live quote"
    );
    assert!(!nifty.spot.quote_at.ever_received());
    assert_eq!(built.state.coverage().spots_live, 0);

    let frame = decode_frame(&ticker(IDX_I, 13, 25_012.5));
    assert_eq!(
        built.state.apply_frame(&frame, 40_000, &mut Vec::new()),
        None
    );

    let nifty = &built.state.underlyings[1];
    assert_eq!(nifty.spot.source, PriceSource::Feed);
    assert_eq!(
        nifty.spot.last_price_units,
        to_price_units(f64::from(25_012.5f32))
    );
    assert!(nifty.spot.quote_at.is_live(generation));
    assert_eq!(built.state.coverage().spots_live, 1);
}

#[test]
fn a_full_packet_reaches_one_contract_and_leaves_every_other_untouched() {
    let mut built = fixture(&[("NIFTY", 25_000), ("BANKNIFTY", 55_000)]);
    built.state.begin_generation();
    let target = nifty_call(&built.state, 25_100);

    let frame = decode_frame(&full(target, 102.5, 102.0, 1_500));
    built.state.apply_frame(&frame, 10_000, &mut Vec::new());

    let mut quoted = Vec::new();
    for underlying in &built.state.underlyings {
        for pair in &underlying.strikes {
            for contract in [&pair.call, &pair.put] {
                if contract.quote_at.ever_received() {
                    quoted.push((underlying.key.symbol.clone(), contract.security_id));
                }
            }
        }
    }

    assert_eq!(
        quoted,
        vec![("NIFTY".to_owned(), target)],
        "exactly one contract may change, and it must be the addressed one"
    );
    assert_eq!(built.state.coverage().contracts_live, 1);
    assert_eq!(built.state.coverage().depth_live, 1);
    assert_eq!(built.state.coverage().unrouted, 0);
}

#[test]
fn a_call_and_its_put_at_one_strike_stay_separate_records() {
    let mut built = fixture(&[("NIFTY", 25_000)]);
    built.state.begin_generation();
    let call = nifty_call(&built.state, 25_000);
    let put = call + 1;

    built.state.apply_frame(
        &decode_frame(&full(call, 300.0, 299.5, 800)),
        5_000,
        &mut Vec::new(),
    );

    let pair = built.state.underlyings[1]
        .strikes
        .iter()
        .find(|pair| pair.call.security_id == call)
        .expect("the ATM pair");
    assert_eq!(pair.put.security_id, put);
    assert_eq!(pair.call.quote.last_price_units, to_price_units(300.0));
    assert!(
        !pair.put.quote_at.ever_received(),
        "a call update must not write through to the put at the same strike"
    );
    assert_eq!(pair.put.quote.last_price_units, None);
}

#[test]
fn a_supplemental_packet_never_refreshes_the_order_book() {
    let mut built = fixture(&[("NIFTY", 25_000)]);
    let generation = built.state.begin_generation();
    let target = nifty_call(&built.state, 25_000);

    built.state.apply_frame(
        &decode_frame(&full(target, 300.0, 299.5, 800)),
        100_000,
        &mut Vec::new(),
    );
    let depth_before = built.state.underlyings[1].strikes[5].call.depth;

    built.state.apply_frame(
        &decode_frame(&open_interest(target, 99_999)),
        5_000_000,
        &mut Vec::new(),
    );

    let contract = built.state.underlyings[1].strikes[5].call;
    assert_eq!(contract.open_interest.current, 99_999);
    assert_eq!(
        contract.depth, depth_before,
        "an open interest packet carries no book and must leave it alone"
    );
    assert_eq!(
        contract.depth_at.age_us(5_000_000, generation),
        Some(4_900_000),
        "depth freshness must still date from the packet that actually carried a book"
    );
    assert_eq!(
        contract.supplemental_at.age_us(5_000_000, generation),
        Some(0)
    );
    assert_eq!(
        built.state.coverage().depth_live,
        1,
        "a supplemental update must not inflate depth coverage"
    );
}

#[test]
fn reconnecting_keeps_the_last_values_and_drops_their_live_eligibility() {
    let mut built = fixture(&[("NIFTY", 25_000)]);
    let first = built.state.begin_generation();
    let target = nifty_call(&built.state, 25_000);
    built.state.apply_frame(
        &decode_frame(&full(target, 300.0, 299.5, 800)),
        100_000,
        &mut Vec::new(),
    );
    built.state.apply_frame(
        &decode_frame(&ticker(IDX_I, 13, 25_010.0)),
        100_000,
        &mut Vec::new(),
    );

    assert_eq!(built.state.coverage().contracts_live, 1);
    assert_eq!(built.state.coverage().spots_live, 1);

    let second = built.state.begin_generation();
    assert_ne!(first, second);

    let contract = built.state.underlyings[1].strikes[5].call;
    assert_eq!(
        contract.quote.last_price_units,
        to_price_units(300.0),
        "the last known price stays readable for diagnostics after a reconnect"
    );
    assert!(contract.quote_at.ever_received());
    assert!(
        !contract.quote_at.is_live(second),
        "a quote from the previous connection cannot be live in the new one"
    );
    assert_eq!(contract.quote_at.age_us(200_000, second), None);
    assert_eq!(built.state.coverage().contracts_live, 0);
    assert_eq!(built.state.coverage().spots_live, 0);
    assert_eq!(built.state.coverage().depth_live, 0);
}

#[test]
fn an_instrument_we_never_subscribed_is_counted_and_written_nowhere() {
    let mut built = fixture(&[("NIFTY", 25_000)]);
    built.state.begin_generation();

    let frame = decode_frame(&full(999_999, 1.0, 0.5, 10));
    built.state.apply_frame(&frame, 10_000, &mut Vec::new());

    assert_eq!(built.state.coverage().unrouted, 1);
    assert_eq!(built.state.coverage().contracts_live, 0);
    assert_eq!(built.state.coverage().packets, 1);
}

#[test]
fn repeated_updates_replace_the_record_rather_than_accumulating_versions() {
    let mut built = fixture(&[("NIFTY", 25_000)]);
    built.state.begin_generation();
    let target = nifty_call(&built.state, 25_000);
    let strikes_before = built.state.underlyings[1].strikes.len();

    for round in 0..500i32 {
        let price = 300.0 + round as f32 * 0.05;
        built.state.apply_frame(
            &decode_frame(&full(target, price, price - 0.5, 800 + round)),
            u64::try_from(round).unwrap_or(0) * 1_000,
            &mut Vec::new(),
        );
    }

    assert_eq!(built.state.underlyings[1].strikes.len(), strikes_before);
    assert_eq!(built.state.contracts(), 22);
    assert_eq!(built.state.coverage().packets, 500);
    assert_eq!(
        built.state.coverage().contracts_live,
        1,
        "five hundred updates describe one live contract, not five hundred"
    );
    let contract = built.state.underlyings[1].strikes[5].call;
    assert_eq!(contract.quote.last_price_units, Some(32_495_000));
}

#[test]
fn a_broker_disconnect_is_returned_rather_than_stored_as_a_quote() {
    let mut built = fixture(&[("NIFTY", 25_000)]);
    built.state.begin_generation();

    let mut bytes = vec![50u8];
    bytes.extend_from_slice(&10i16.to_le_bytes());
    bytes.push(NSE_FNO);
    bytes.extend_from_slice(&nifty_call(&built.state, 25_000).to_le_bytes());
    bytes.extend_from_slice(&805i16.to_le_bytes());

    assert_eq!(
        built
            .state
            .apply_frame(&decode_frame(&bytes), 10_000, &mut Vec::new()),
        Some(805)
    );
    assert_eq!(built.state.coverage().contracts_live, 0);
    assert_eq!(built.state.coverage().unrouted, 0);
}

#[test]
fn a_band_at_the_ladder_edge_reports_short_coverage_instead_of_inventing_strikes() {
    let built = fixture(&[("NIFTY", 24_000), ("BANKNIFTY", 55_000)]);

    let short: Vec<(String, usize)> = built
        .report
        .short
        .iter()
        .map(|(key, taken)| (key.symbol.clone(), *taken))
        .collect();
    assert_eq!(short, vec![("NIFTY".to_owned(), 6)]);

    let nifty = built
        .state
        .underlyings
        .iter()
        .find(|underlying| underlying.key.symbol == "NIFTY")
        .expect("NIFTY is in the fixture");
    assert_eq!(nifty.strikes.len(), 6);
    assert_eq!(built.report.legs, 12 + 22);
}

#[test]
fn the_touch_reads_as_unavailable_when_a_side_has_no_quantity() {
    let mut built = fixture(&[("NIFTY", 25_000)]);
    built.state.begin_generation();
    let target = nifty_call(&built.state, 25_000);

    built.state.apply_frame(
        &decode_frame(&full(target, 300.0, 299.5, 0)),
        10_000,
        &mut Vec::new(),
    );

    let contract = built.state.underlyings[1].strikes[5].call;
    assert_eq!(
        contract.depth[0],
        DepthLevel {
            bid: DepthSide {
                price_units: Some(29_950_000),
                quantity: 0,
                orders: 3,
            },
            ask: DepthSide {
                price_units: Some(29_960_000),
                quantity: 5,
                orders: 2,
            },
        }
    );
    assert!(
        !contract.depth[0].bid.is_available(),
        "a priced level with no quantity is not a fillable bid"
    );
    assert!(contract.depth[0].ask.is_available());
}

#[test]
fn an_instrument_counts_once_a_second_however_many_updates_it_sends() {
    let mut built = fixture(&[("NIFTY", 25_000)]);
    built.state.begin_generation();
    let call = nifty_call(&built.state, 25_000);
    let put = call + 1;

    for round in 0..40i32 {
        built.state.apply_frame(
            &decode_frame(&full(call, 300.0 + round as f32, 299.0, 800)),
            1_000_000 + u64::try_from(round).unwrap_or(0) * 10_000,
            &mut Vec::new(),
        );
    }
    built.state.apply_frame(
        &decode_frame(&full(put, 120.0, 119.5, 400)),
        1_400_000,
        &mut Vec::new(),
    );
    built.state.apply_frame(
        &decode_frame(&ticker(IDX_I, 13, 25_010.0)),
        1_500_000,
        &mut Vec::new(),
    );

    built.state.apply_frame(
        &decode_frame(&full(call, 305.0, 304.0, 900)),
        2_000_000,
        &mut Vec::new(),
    );

    assert_eq!(
        built.state.coverage().updated_last_second,
        3,
        "forty updates to one leg, one to its put and one spot tick is three instruments in that \
         second, not forty-two"
    );
}

#[test]
fn a_second_with_no_frames_reports_no_instruments_rather_than_the_last_count() {
    let mut built = fixture(&[("NIFTY", 25_000)]);
    built.state.begin_generation();
    let call = nifty_call(&built.state, 25_000);

    built.state.apply_frame(
        &decode_frame(&full(call, 300.0, 299.0, 800)),
        5_000_000,
        &mut Vec::new(),
    );
    built.state.apply_frame(
        &decode_frame(&full(call, 301.0, 300.0, 800)),
        6_000_000,
        &mut Vec::new(),
    );
    assert_eq!(built.state.coverage().updated_last_second, 1);

    built.state.apply_frame(
        &decode_frame(&full(call, 302.0, 301.0, 800)),
        9_000_000,
        &mut Vec::new(),
    );
    assert_eq!(
        built.state.coverage().updated_last_second,
        0,
        "a silent second must read as silent, not carry the last busy one forward"
    );
}

#[test]
fn the_tick_count_is_the_instruments_in_the_frame_just_applied() {
    let mut built = fixture(&[("NIFTY", 25_000), ("BANKNIFTY", 55_000)]);
    built.state.begin_generation();
    let call = nifty_call(&built.state, 25_000);

    let mut batch = Vec::new();
    batch.extend_from_slice(&ticker(IDX_I, 13, 25_010.0));
    batch.extend_from_slice(&full(call, 300.0, 299.0, 800));
    batch.extend_from_slice(&full(call + 1, 120.0, 119.0, 400));
    built
        .state
        .apply_frame(&decode_frame(&batch), 1_000_000, &mut Vec::new());

    assert_eq!(built.state.coverage().updates_this_tick, 3);

    built.state.apply_frame(
        &decode_frame(&ticker(IDX_I, 13, 25_011.0)),
        1_100_000,
        &mut Vec::new(),
    );
    assert_eq!(
        built.state.coverage().updates_this_tick,
        1,
        "the tick count describes the frame just applied, not a running total"
    );

    built.state.apply_frame(
        &decode_frame(&full(999_999, 1.0, 0.5, 10)),
        1_200_000,
        &mut Vec::new(),
    );
    assert_eq!(
        built.state.coverage().updates_this_tick,
        0,
        "a packet for an instrument we never subscribed updates nothing"
    );
}

#[test]
fn reconnecting_starts_both_rate_counters_again() {
    let mut built = fixture(&[("NIFTY", 25_000)]);
    built.state.begin_generation();
    let call = nifty_call(&built.state, 25_000);
    built.state.apply_frame(
        &decode_frame(&full(call, 300.0, 299.0, 800)),
        1_000_000,
        &mut Vec::new(),
    );
    built.state.apply_frame(
        &decode_frame(&full(call, 301.0, 300.0, 800)),
        2_000_000,
        &mut Vec::new(),
    );
    assert_eq!(built.state.coverage().updated_last_second, 1);
    assert_eq!(built.state.coverage().updates_this_tick, 1);

    built.state.begin_generation();

    assert_eq!(built.state.coverage().updated_last_second, 0);
    assert_eq!(built.state.coverage().updates_this_tick, 0);
}

#[test]
fn updates_and_instruments_are_counted_apart_for_the_same_second() {
    let mut built = fixture(&[("NIFTY", 25_000)]);
    built.state.begin_generation();
    let call = nifty_call(&built.state, 25_000);
    let mut sweeps = Vec::new();

    for round in 0..12u64 {
        built.state.apply_frame(
            &decode_frame(&full(call, 300.0, 299.0, 800)),
            1_000_000 + round * 1_000,
            &mut sweeps,
        );
    }
    built.state.apply_frame(
        &decode_frame(&ticker(IDX_I, 13, 25_010.0)),
        2_000_000,
        &mut sweeps,
    );

    let coverage = built.state.coverage();
    assert_eq!(
        coverage.updated_last_second, 1,
        "one instrument sent everything in that second"
    );
    assert_eq!(
        coverage.updates_last_second, 12,
        "it sent twelve updates, and the pair of numbers is what shows the difference"
    );
}

fn every_security_id(state: &MarketState) -> Vec<(u8, i32)> {
    let mut ids = Vec::new();
    for underlying in &state.underlyings {
        ids.push((IDX_I, underlying.spot.security_id));
        for pair in &underlying.strikes {
            ids.push((NSE_FNO, pair.call.security_id));
            ids.push((NSE_FNO, pair.put.security_id));
        }
    }
    ids
}

fn drive(state: &mut MarketState, ids: &[(u8, i32)], from_us: u64, sweeps: &mut Vec<u64>) -> u64 {
    let mut at = from_us;
    for (segment, id) in ids {
        let bytes = if *segment == IDX_I {
            ticker(IDX_I, *id, 25_000.0)
        } else {
            full(*id, 100.0, 99.5, 500)
        };
        state.apply_frame(&decode_frame(&bytes), at, sweeps);
        at += 1_000;
    }
    at
}

#[test]
fn a_sweep_completes_only_when_every_instrument_has_updated_once() {
    let mut built = fixture(&[("NIFTY", 25_000), ("BANKNIFTY", 55_000)]);
    built.state.begin_generation();
    let ids = every_security_id(&built.state);
    let mut sweeps = Vec::new();

    assert_eq!(
        ids.len(),
        46,
        "two chains of eleven strikes plus their spots"
    );

    let at = drive(&mut built.state, &ids[..ids.len() - 1], 0, &mut sweeps);
    assert!(
        sweeps.is_empty(),
        "forty-five of forty-six is not a swept universe"
    );
    assert_eq!(built.state.coverage().sweep_seen, 45);

    let last = ids[ids.len() - 1];
    built.state.apply_frame(
        &decode_frame(&full(last.1, 100.0, 99.5, 500)),
        at,
        &mut sweeps,
    );

    assert_eq!(
        sweeps,
        vec![at],
        "the sample is the time from the first update of the sweep to the last instrument \
         joining it"
    );
    assert_eq!(built.state.coverage().sweeps_completed, 1);
    assert_eq!(
        built.state.coverage().sweep_seen,
        0,
        "the next sweep starts empty"
    );
}

#[test]
fn a_second_sweep_is_measured_from_the_end_of_the_first() {
    let mut built = fixture(&[("NIFTY", 25_000), ("BANKNIFTY", 55_000)]);
    built.state.begin_generation();
    let ids = every_security_id(&built.state);
    let mut sweeps = Vec::new();

    let after_first = drive(&mut built.state, &ids, 0, &mut sweeps);
    assert_eq!(sweeps.len(), 1);
    let first = sweeps[0];

    drive(&mut built.state, &ids, after_first + 500_000, &mut sweeps);

    assert_eq!(sweeps.len(), 2);
    assert_eq!(
        built.state.coverage().sweeps_completed,
        2,
        "a repeating measurement is the point; one sweep says nothing about cadence"
    );
    assert!(
        sweeps[1] > first,
        "the second sweep began where the first ended, so a half second idle gap belongs to it"
    );
}

#[test]
fn an_instrument_updating_repeatedly_does_not_advance_the_sweep() {
    let mut built = fixture(&[("NIFTY", 25_000), ("BANKNIFTY", 55_000)]);
    built.state.begin_generation();
    let call = nifty_call(&built.state, 25_000);
    let mut sweeps = Vec::new();

    for round in 0..200u64 {
        built.state.apply_frame(
            &decode_frame(&full(call, 300.0, 299.0, 800)),
            round * 1_000,
            &mut sweeps,
        );
    }

    assert_eq!(
        built.state.coverage().sweep_seen,
        1,
        "two hundred updates from one leg is one instrument covered, not two hundred"
    );
    assert!(sweeps.is_empty());
}

#[test]
fn a_reconnect_abandons_the_sweep_in_flight() {
    let mut built = fixture(&[("NIFTY", 25_000), ("BANKNIFTY", 55_000)]);
    built.state.begin_generation();
    let ids = every_security_id(&built.state);
    let mut sweeps = Vec::new();

    drive(&mut built.state, &ids[..20], 0, &mut sweeps);
    assert_eq!(built.state.coverage().sweep_seen, 20);

    built.state.begin_generation();
    assert_eq!(
        built.state.coverage().sweep_seen,
        0,
        "a sweep spanning a reconnect would measure the outage rather than the feed"
    );

    drive(&mut built.state, &ids, 1_000_000, &mut sweeps);
    assert_eq!(
        sweeps.len(),
        1,
        "the new connection must cover every instrument again before a sweep counts"
    );
}

#[test]
fn the_oldest_activity_is_the_worst_in_the_whole_universe() {
    let mut built = fixture(&[("NIFTY", 25_000), ("BANKNIFTY", 55_000)]);
    built.state.begin_generation();
    let ids = every_security_id(&built.state);
    let mut sweeps = Vec::new();

    let activity = built.state.coverage().activity;
    assert_eq!(
        activity.oldest_at_us, None,
        "nothing has updated, so there is no observation to date"
    );
    assert_eq!(activity.missing, ids.len());
    assert_eq!(activity.tracked, ids.len());

    drive(&mut built.state, &ids, 1_000_000, &mut sweeps);
    built.state.apply_frame(
        &decode_frame(&ticker(IDX_I, 13, 25_000.0)),
        3_000_000,
        &mut sweeps,
    );

    let activity = built.state.coverage().activity;
    assert_eq!(activity.missing, 0, "every instrument has spoken once");
    assert_eq!(
        activity.oldest_at_us,
        Some(1_000_000),
        "the aggregate is the timestamp of the earliest surviving observation, so the age can be \
         taken against any later clock reading rather than frozen at scan time"
    );
}

#[test]
fn an_instrument_that_never_speaks_is_counted_rather_than_hidden() {
    let mut built = fixture(&[("NIFTY", 25_000), ("BANKNIFTY", 55_000)]);
    built.state.begin_generation();
    let ids = every_security_id(&built.state);
    let mut sweeps = Vec::new();

    drive(
        &mut built.state,
        &ids[..ids.len() - 2],
        1_000_000,
        &mut sweeps,
    );
    built.state.apply_frame(
        &decode_frame(&ticker(IDX_I, 13, 25_000.0)),
        4_000_000,
        &mut sweeps,
    );

    let activity = built.state.coverage().activity;
    assert_eq!(
        activity.missing, 2,
        "two legs have sent nothing, and the oldest reading cannot speak for them"
    );
    assert_eq!(activity.oldest_at_us, Some(1_000_000));
    assert_eq!(activity.tracked, ids.len());
}

#[test]
fn a_reconnect_makes_every_instrument_unheard_from_again() {
    let mut built = fixture(&[("NIFTY", 25_000), ("BANKNIFTY", 55_000)]);
    built.state.begin_generation();
    let ids = every_security_id(&built.state);
    let mut sweeps = Vec::new();

    drive(&mut built.state, &ids, 1_000_000, &mut sweeps);
    built.state.apply_frame(
        &decode_frame(&ticker(IDX_I, 13, 25_000.0)),
        3_000_000,
        &mut sweeps,
    );
    assert_eq!(built.state.coverage().activity.missing, 0);

    built.state.begin_generation();

    let coverage = built.state.coverage();
    assert_eq!(
        coverage.activity.oldest_at_us, None,
        "quotes from the previous connection cannot vouch for freshness on this one"
    );
    assert_eq!(coverage.activity.missing, ids.len());
    assert_eq!(coverage.books.oldest_at_us, None);
    assert_eq!(coverage.spot_quotes.oldest_at_us, None);
}

#[test]
fn a_supplemental_packet_is_activity_and_not_book_freshness() {
    let mut built = fixture(&[("NIFTY", 25_000)]);
    built.state.begin_generation();
    let target = nifty_call(&built.state, 25_000);
    let mut sweeps = Vec::new();

    built.state.apply_frame(
        &decode_frame(&full(target, 300.0, 299.5, 800)),
        1_000_000,
        &mut sweeps,
    );
    built.state.apply_frame(
        &decode_frame(&open_interest(target, 99_999)),
        2_000_000,
        &mut sweeps,
    );

    let coverage = built.state.coverage();
    assert_eq!(
        coverage.activity.oldest_at_us,
        Some(2_000_000),
        "an open interest packet is recognised activity and carries the instrument forward"
    );
    assert_eq!(
        coverage.books.oldest_at_us,
        Some(1_000_000),
        "it carries no book, so executable depth is still as old as the full packet that did"
    );
    assert_eq!(
        coverage.activity.tracked, 24,
        "two spots and twenty-two legs"
    );
    assert_eq!(coverage.books.tracked, 22, "only option legs have a book");
    assert_eq!(coverage.spot_quotes.tracked, 2);
    assert_eq!(
        coverage.spot_quotes.missing, 2,
        "a REST seed is not a feed quote, so neither spot has quoted in this generation"
    );
}

#[test]
fn the_scan_reflects_the_frame_that_triggered_it() {
    let mut built = fixture(&[("NIFTY", 25_000), ("BANKNIFTY", 55_000)]);
    built.state.begin_generation();
    let ids = every_security_id(&built.state);
    let mut sweeps = Vec::new();

    let mut batch = Vec::new();
    for (segment, id) in &ids {
        if *segment == IDX_I {
            batch.extend_from_slice(&ticker(IDX_I, *id, 25_000.0));
        } else {
            batch.extend_from_slice(&full(*id, 100.0, 99.5, 500));
        }
    }
    built
        .state
        .apply_frame(&decode_frame(&batch), 1_100_000, &mut sweeps);

    let activity = built.state.coverage().activity;
    assert_eq!(
        activity.missing, 0,
        "the frame that crossed the second boundary carried every instrument, so the scan it \
         triggered must run after its packets rather than before them"
    );
    assert_eq!(activity.oldest_at_us, Some(1_100_000));
}

fn captured(state: &mut MarketState, now_us: u64) -> EvaluationSnapshot {
    let mut buffer = EvaluationSnapshot::empty();
    state.capture_into(&mut buffer, now_us, std::time::Instant::now());
    buffer
}

fn depth_of(snapshot: &EvaluationSnapshot, security_id: i32) -> ContractQuote {
    *snapshot
        .contracts
        .iter()
        .find(|quote| quote.security_id == security_id)
        .expect("the contract is in the projection")
}

#[test]
fn a_first_capture_copies_the_whole_universe_and_reports_that_it_did() {
    let mut fixture = fixture(&[("NIFTY", 24_500), ("BANKNIFTY", 55_000)]);
    fixture.state.begin_generation();

    let snapshot = captured(&mut fixture.state, 1_000);

    assert!(snapshot.stats.full_copy);
    assert_eq!(snapshot.stats.sequence, 1);
    assert_eq!(snapshot.contracts.len(), fixture.state.contracts());
    assert_eq!(snapshot.stats.copied_contracts, snapshot.contracts.len());
    assert_eq!(snapshot.stats.tracked_contracts, snapshot.contracts.len());
    assert_eq!(snapshot.underlyings.len(), 2);
}

#[test]
fn a_second_capture_copies_only_what_the_feed_touched() {
    let mut fixture = fixture(&[("NIFTY", 24_500), ("BANKNIFTY", 55_000)]);
    fixture.state.begin_generation();
    let mut buffer = EvaluationSnapshot::empty();
    fixture
        .state
        .capture_into(&mut buffer, 1_000, std::time::Instant::now());
    let tracked = buffer.stats.tracked_contracts;
    assert!(tracked > 2);

    let id = nifty_call(&fixture.state, 24_500);
    let mut sweeps = Vec::new();
    fixture.state.apply_frame(
        &decode_frame(&full(id, 120.0, 119.0, 600)),
        2_000,
        &mut sweeps,
    );

    fixture
        .state
        .capture_into(&mut buffer, 3_000, std::time::Instant::now());

    assert!(!buffer.stats.full_copy);
    assert_eq!(
        buffer.stats.copied_contracts, 1,
        "one contract changed, so one record is copied rather than {tracked}"
    );
    assert_eq!(buffer.stats.tracked_contracts, tracked);
    assert_eq!(buffer.stats.sequence, 2);
}

#[test]
fn a_capture_after_no_updates_copies_nothing_and_still_advances_its_sequence() {
    let mut fixture = fixture(&[("NIFTY", 24_500), ("BANKNIFTY", 55_000)]);
    fixture.state.begin_generation();
    let mut buffer = EvaluationSnapshot::empty();
    fixture
        .state
        .capture_into(&mut buffer, 1_000, std::time::Instant::now());

    fixture
        .state
        .capture_into(&mut buffer, 2_000, std::time::Instant::now());

    assert_eq!(buffer.stats.copied_contracts, 0);
    assert_eq!(buffer.stats.copied_underlyings, 0);
    assert_eq!(buffer.stats.sequence, 2);
    assert_eq!(buffer.captured_us, 2_000);
}

#[test]
fn a_feed_update_cannot_reach_a_snapshot_a_reader_already_holds() {
    let mut fixture = fixture(&[("NIFTY", 24_500), ("BANKNIFTY", 55_000)]);
    fixture.state.begin_generation();
    let id = nifty_call(&fixture.state, 24_500);
    let mut sweeps = Vec::new();
    fixture.state.apply_frame(
        &decode_frame(&full(id, 120.0, 119.0, 600)),
        1_000,
        &mut sweeps,
    );

    let published = Arc::new(captured(&mut fixture.state, 2_000));
    let held = Arc::clone(&published);
    let before = depth_of(&held, id);
    assert_eq!(before.depth[0].bid.quantity, 600);

    fixture.state.apply_frame(
        &decode_frame(&full(id, 130.0, 129.0, 900)),
        3_000,
        &mut sweeps,
    );
    let after_owner = captured(&mut fixture.state, 4_000);

    assert_eq!(
        depth_of(&held, id),
        before,
        "applying a frame must not mutate a snapshot a reader is holding"
    );
    assert_eq!(depth_of(&after_owner, id).depth[0].bid.quantity, 900);
    assert!(depth_of(&after_owner, id).book_revision > before.book_revision);
}

#[test]
fn a_supplemental_update_does_not_advance_the_book_revision() {
    let mut fixture = fixture(&[("NIFTY", 24_500), ("BANKNIFTY", 55_000)]);
    fixture.state.begin_generation();
    let id = nifty_call(&fixture.state, 24_500);
    let mut sweeps = Vec::new();
    fixture.state.apply_frame(
        &decode_frame(&full(id, 120.0, 119.0, 600)),
        1_000,
        &mut sweeps,
    );
    let first = captured(&mut fixture.state, 2_000);
    let revision = depth_of(&first, id).book_revision;

    fixture
        .state
        .apply_frame(&decode_frame(&open_interest(id, 4_242)), 3_000, &mut sweeps);
    let second = captured(&mut fixture.state, 4_000);

    assert_eq!(
        depth_of(&second, id).book_revision,
        revision,
        "open interest is not a book change"
    );
    assert_eq!(depth_of(&second, id).depth, depth_of(&first, id).depth);
}

#[test]
fn a_new_generation_forces_a_full_copy_and_drops_live_eligibility() {
    let mut fixture = fixture(&[("NIFTY", 24_500), ("BANKNIFTY", 55_000)]);
    fixture.state.begin_generation();
    let id = nifty_call(&fixture.state, 24_500);
    let mut sweeps = Vec::new();
    fixture.state.apply_frame(
        &decode_frame(&full(id, 120.0, 119.0, 600)),
        1_000,
        &mut sweeps,
    );
    let mut buffer = EvaluationSnapshot::empty();
    fixture
        .state
        .capture_into(&mut buffer, 2_000, std::time::Instant::now());
    assert!(depth_of(&buffer, id).book_live);

    fixture.state.begin_generation();
    fixture
        .state
        .capture_into(&mut buffer, 3_000, std::time::Instant::now());

    assert!(buffer.stats.full_copy);
    let quote = depth_of(&buffer, id);
    assert!(
        !quote.book_live,
        "a reconnect makes the previous connection's book ineligible"
    );
    assert_eq!(
        quote.depth[0].bid.quantity, 600,
        "the retained value survives; only its liveness is dropped"
    );
}

#[test]
fn the_newest_update_age_is_recorded_rather_than_used_to_reject() {
    let mut fixture = fixture(&[("NIFTY", 24_500), ("BANKNIFTY", 55_000)]);
    fixture.state.begin_generation();
    let id = nifty_call(&fixture.state, 24_500);
    let mut sweeps = Vec::new();
    fixture.state.apply_frame(
        &decode_frame(&full(id, 120.0, 119.0, 600)),
        1_000,
        &mut sweeps,
    );

    let snapshot = captured(&mut fixture.state, 9_000);

    assert_eq!(snapshot.newest_update_us, Some(1_000));
    assert_eq!(snapshot.stats.newest_update_age_us, Some(8_000));
    assert!(
        depth_of(&snapshot, id).book_live,
        "an eight millisecond age is recorded, never a rejection"
    );
}

#[test]
fn a_recycled_buffer_that_missed_a_capture_still_publishes_every_update() {
    let mut fixture = fixture(&[("NIFTY", 24_500), ("BANKNIFTY", 55_000)]);
    fixture.state.begin_generation();
    let id = nifty_call(&fixture.state, 24_500);
    let mut sweeps = Vec::new();
    let mut older = EvaluationSnapshot::empty();
    fixture
        .state
        .capture_into(&mut older, 1_000, std::time::Instant::now());

    fixture.state.apply_frame(
        &decode_frame(&full(id, 120.0, 119.0, 600)),
        2_000,
        &mut sweeps,
    );
    let mut newer = EvaluationSnapshot::empty();
    fixture
        .state
        .capture_into(&mut newer, 3_000, std::time::Instant::now());
    fixture
        .state
        .capture_into(&mut older, 4_000, std::time::Instant::now());

    let published = depth_of(&older, id);
    assert!(
        published.book_live,
        "the pool alternates buffers, so the one reused here missed the capture that carried \
         this book, and must not publish it as never received"
    );
    assert_eq!(published.depth, depth_of(&newer, id).depth);
}

fn expiring_today(strike: i64, option_type: OptionType, id: i32) -> OptionContract {
    OptionContract {
        expiry: AS_OF.to_owned(),
        ..contract("NIFTY", strike, option_type, id)
    }
}

#[test]
fn a_held_box_outside_the_entry_ladders_is_subscribed_priced_and_never_offered_for_entry() {
    let held = [
        expiring_today(24_000, OptionType::Call, 900_001),
        expiring_today(24_500, OptionType::Call, 900_002),
        expiring_today(24_500, OptionType::Put, 900_003),
        expiring_today(24_000, OptionType::Put, 900_004),
    ];
    let mut built = fixture_holding(&[("NIFTY", 25_000)], &held);
    let in_band = nifty_call(&built.state, 25_100);
    let ladder_legs = built.state.contracts() - held.len();
    assert_eq!(built.report.retained, 4);
    assert!(
        built
            .state
            .option_subscriptions()
            .iter()
            .any(|subscription| subscription.security_id == "900001"),
        "a retained contract is in the subscription, or the feed never prices it"
    );

    built.state.begin_generation();
    for id in [900_001, 900_002, 900_003, 900_004] {
        let frame = decode_frame(&full(id, 12.5, 12.0, 1_500));
        built.state.apply_frame(&frame, 10_000, &mut Vec::new());
    }
    let mut snapshot = EvaluationSnapshot::empty();
    built
        .state
        .capture_into(&mut snapshot, 20_000, std::time::Instant::now());
    let legs = crate::box_arbitrage::watcher::monitor::locate(
        &snapshot,
        [900_001, 900_002, 900_003, 900_004],
    )
    .expect("the monitor finds every leg of the held box by its security id");

    assert!(legs.iter().all(|at| snapshot.contracts[*at].book_live));
    assert!(legs.iter().all(|at| *at >= ladder_legs));
    assert!(
        snapshot.underlyings.iter().all(|underlying| underlying
            .strikes
            .iter()
            .all(|slot| !legs.contains(&slot.call) && !legs.contains(&slot.put))),
        "no strike window reaches a retained contract, so the selector can never offer it"
    );
    assert_eq!(built.state.coverage().unrouted, 0);

    let doubled = fixture_holding(
        &[("NIFTY", 25_000)],
        &[contract("NIFTY", 25_100, OptionType::Call, in_band)],
    );
    assert_eq!(
        doubled.report.retained, 0,
        "a held leg already in its ladder is subscribed once, not twice"
    );
    assert_eq!(doubled.report.duplicate_routes, 0);
}
