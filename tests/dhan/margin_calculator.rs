use super::*;

use crate::box_arbitrage::strategy::box_math::Direction;
use crate::control::profiles::ProductKind;

fn key(direction: Direction) -> MarginKey {
    MarginKey {
        contract_ids: [11, 22, 33, 44],
        direction,
        quantity: 50,
        product: ProductKind::Margin,
        limit_units: [350 * 100_000, 100 * 100_000, 330 * 100_000, 105 * 100_000],
    }
}

#[test]
fn a_long_box_asks_the_broker_for_the_sides_it_would_actually_send() {
    let request = build_request(
        "CLIENT1",
        &key(Direction::Long),
        ExchangeSegment::NseFno,
        Holding::Alone,
    );

    assert_eq!(request.scrip_list.len(), 4);
    assert_eq!(request.dhan_client_id, "CLIENT1");
    assert!(
        !request.include_position && !request.include_order,
        "the basket is estimated on its own, so both flags travel explicitly"
    );

    let sides: Vec<&str> = request
        .scrip_list
        .iter()
        .map(|leg| leg.transaction_type)
        .collect();
    assert_eq!(sides, vec!["BUY", "SELL", "BUY", "SELL"]);
    let ids: Vec<&str> = request
        .scrip_list
        .iter()
        .map(|leg| leg.security_id.as_str())
        .collect();
    assert_eq!(ids, vec!["11", "22", "33", "44"]);
}

#[test]
fn a_short_box_reverses_every_side() {
    let long = build_request(
        "CLIENT1",
        &key(Direction::Long),
        ExchangeSegment::NseFno,
        Holding::Alone,
    );
    let short = build_request(
        "CLIENT1",
        &key(Direction::Short),
        ExchangeSegment::NseFno,
        Holding::Alone,
    );

    for (long_leg, short_leg) in long.scrip_list.iter().zip(short.scrip_list.iter()) {
        assert_ne!(long_leg.transaction_type, short_leg.transaction_type);
    }
}

#[test]
fn the_limit_price_crosses_the_wire_in_rupees_not_price_units() {
    let request = build_request(
        "CLIENT1",
        &key(Direction::Long),
        ExchangeSegment::NseFno,
        Holding::Alone,
    );

    assert!((request.scrip_list[0].price - 350.0).abs() < 1e-9);
    assert_eq!(request.scrip_list[0].quantity, 50);
    assert_eq!(request.scrip_list[0].product_type, "MARGIN");
}

#[test]
fn a_usable_total_is_read_from_any_of_the_documented_field_names() {
    for body in [
        r#"{"totalMargin": 41234.56}"#,
        r#"{"totalMarginRequired": 41234.56}"#,
        r#"{"total_margin": 41234.56}"#,
    ] {
        assert_eq!(read_total(body), Ok(Money::from_paise(4_123_456)));
    }
}

#[test]
fn the_multi_response_reads_as_the_strings_the_vendor_actually_sends() {
    let documented = r#"{
        "total_margin": "150000.00",
        "span_margin": "100000.00",
        "exposure_margin": "50000.00",
        "equity_margin": "0.00",
        "fo_margin": "150000.00",
        "commodity_margin": "0.00",
        "currency": "0.00",
        "hedge_benefit": "25000.00"
    }"#;
    assert_eq!(
        read_total(documented),
        Ok(Money::from_rupees(150_000)),
        "the multi endpoint types every total as a string; a parser written for the \
         single-order endpoint's floats reads nothing at all"
    );

    for (body, paise) in [
        (r#"{"total_margin": "41234.56"}"#, 4_123_456),
        (r#"{"total_margin": " 41234.56 "}"#, 4_123_456),
        (r#"{"total_margin": "41234.565"}"#, 4_123_457),
        (r#"{"total_margin": 41234.56}"#, 4_123_456),
        (r#"{"total_margin": "1e5"}"#, 10_000_000),
    ] {
        assert_eq!(
            read_total(body),
            Ok(Money::from_paise(paise)),
            "{body} did not read as {paise} paise"
        );
    }
}

#[test]
fn a_string_that_is_not_a_number_names_what_it_found() {
    for body in [
        r#"{"total_margin": "150,000.00"}"#,
        r#"{"total_margin": "Rs 150000"}"#,
        r#"{"total_margin": ""}"#,
        r#"{"total_margin": "0.00"}"#,
        r#"{"total_margin": "-1"}"#,
        r#"{"total_margin": {"amount": "1"}}"#,
        r#"{"total_margin": ["1"]}"#,
        r#"{"total_margin": true}"#,
    ] {
        let refusal = read_total(body).expect_err("this cannot be a margin total");
        assert!(!refusal.is_empty(), "{body} was refused without saying why");
    }
    let refusal = read_total(r#"{"total_margin": "150,000.00"}"#).expect_err("refused");
    assert!(
        refusal.contains("total_margin") && refusal.contains("150,000.00"),
        "a refusal has to carry the field and the value a live call returned: {refusal}"
    );
}

#[test]
fn a_zero_or_negative_total_is_unknown_and_never_a_free_box() {
    for body in [
        r#"{"totalMargin": 0}"#,
        r#"{"totalMargin": -5}"#,
        r#"{"totalMargin": null}"#,
        r#"{}"#,
    ] {
        assert!(
            read_total(body).is_err(),
            "{body} must not read as a satisfied margin requirement"
        );
    }
}

#[test]
fn a_malformed_body_is_refused_rather_than_guessed() {
    assert!(read_total("not json").is_err());
    assert!(read_total(r#"{"totalMargin": "many"}"#).is_err());
}

#[test]
fn the_body_carries_the_documented_field_names_and_nothing_undocumented() {
    let request = build_request(
        "CLIENT1",
        &key(Direction::Long),
        ExchangeSegment::NseFno,
        Holding::Alone,
    );
    let body = serde_json::to_value(&request).expect("the request encodes");

    for field in [
        "dhanClientId",
        "includePosition",
        "includeOrder",
        "scripList",
    ] {
        assert!(body.get(field).is_some(), "{field} is missing");
    }
    assert!(
        body.get("includePositions").is_none(),
        "the plural matches neither of Dhan's samples"
    );
    let leg = &body["scripList"][0];
    for field in [
        "exchangeSegment",
        "transactionType",
        "quantity",
        "productType",
        "securityId",
        "price",
    ] {
        assert!(leg.get(field).is_some(), "{field} is missing from a leg");
    }
    assert!(
        leg.get("orderType").is_none(),
        "orderType is not a documented margin-calculator field"
    );
}

#[test]
fn the_pre_trade_request_counts_what_the_account_already_holds_and_has_working() {
    let request = build_request(
        "CLIENT1",
        &key(Direction::Long),
        ExchangeSegment::NseFno,
        Holding::WithPositionsAndOrders,
    );
    assert!(request.include_position && request.include_order);
}
