use super::*;

use crate::dhan_api::instruments::master::to_strike_units;
use crate::dhan_api::instruments::segments::ExchangeSegment;

fn spot(segment: ExchangeSegment, id: &str) -> Subscription {
    Subscription {
        segment,
        security_id: id.to_owned(),
    }
}

fn envelope(raw: &str) -> LtpEnvelope {
    serde_json::from_str(raw).expect("the fixture mirrors the documented response")
}

#[test]
fn the_request_groups_security_ids_by_segment_as_the_api_expects() {
    let grouped = body(&[
        spot(ExchangeSegment::IdxI, "13"),
        spot(ExchangeSegment::NseEq, "10099"),
        spot(ExchangeSegment::IdxI, "25"),
    ]);

    assert_eq!(grouped.get("IDX_I"), Some(&vec![13, 25]));
    assert_eq!(grouped.get("NSE_EQ"), Some(&vec![10099]));
    assert_eq!(grouped.len(), 2);
}

#[test]
fn a_documented_response_maps_back_onto_the_instruments_asked_for() {
    let asked = vec![
        spot(ExchangeSegment::IdxI, "13"),
        spot(ExchangeSegment::NseEq, "11536"),
    ];
    let prices = collect(
        &asked,
        &envelope(
            r#"{"status":"success","data":{
                "IDX_I":{"13":{"last_price":23416.05}},
                "NSE_EQ":{"11536":{"last_price":4520}}
            }}"#,
        ),
    );

    assert_eq!(prices.requested, 2);
    assert!(prices.missing.is_empty());
    assert_eq!(
        prices.units.get(&asked[0]).copied(),
        Some(to_strike_units(23416.05)),
        "a price must survive the round trip into strike units without drifting"
    );
    assert_eq!(
        prices.units.get(&asked[1]).copied(),
        Some(to_strike_units(4520.0))
    );
}

#[test]
fn an_instrument_the_api_omitted_is_reported_missing_not_priced_at_zero() {
    let asked = vec![
        spot(ExchangeSegment::NseEq, "10099"),
        spot(ExchangeSegment::NseEq, "99999"),
    ];
    let prices = collect(
        &asked,
        &envelope(r#"{"status":"success","data":{"NSE_EQ":{"10099":{"last_price":875.3}}}}"#),
    );

    assert_eq!(prices.units.len(), 1);
    assert_eq!(
        prices.missing,
        vec![spot(ExchangeSegment::NseEq, "99999")],
        "a silently absent instrument must be named, or its chain vanishes without explanation"
    );
}

#[test]
fn a_zero_price_counts_as_missing_because_it_would_centre_the_band_on_nothing() {
    let asked = vec![spot(ExchangeSegment::NseEq, "10099")];
    let prices = collect(
        &asked,
        &envelope(r#"{"status":"success","data":{"NSE_EQ":{"10099":{"last_price":0}}}}"#),
    );

    assert!(prices.units.is_empty());
    assert_eq!(prices.missing.len(), 1);
}

#[test]
fn a_response_with_no_price_field_at_all_does_not_panic() {
    let asked = vec![spot(ExchangeSegment::NseEq, "10099")];
    let prices = collect(
        &asked,
        &envelope(r#"{"status":"success","data":{"NSE_EQ":{"10099":{}}}}"#),
    );

    assert!(prices.units.is_empty());
    assert_eq!(prices.missing.len(), 1);
}
