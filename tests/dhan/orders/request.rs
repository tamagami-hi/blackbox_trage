use super::*;
use serde_json::Value;

fn envelope() -> Envelope {
    Envelope {
        segment: ExchangeSegment::NseFno,
        product: ProductKind::Margin,
        order_type: OrderType::Limit,
        validity: Validity::Day,
    }
}

fn leg() -> Leg {
    Leg {
        side: Side::Buy,
        security_id: 70_001,
        limit_units: 35_005_000,
        quantity_units: 100,
    }
}

fn sent(envelope: &Envelope, leg: &Leg) -> Value {
    sent_as(envelope, Kind::Entry, leg)
}

fn sent_as(envelope: &Envelope, kind: Kind, leg: &Leg) -> Value {
    let placement = place("1000000009", envelope, kind, leg, "2026-09-23-000001-e0")
        .expect("the leg is sendable");
    serde_json::to_value(&placement).expect("the request encodes")
}

#[test]
fn the_body_carries_every_field_the_orders_endpoint_names() {
    let body = sent(&envelope(), &leg());
    assert_eq!(body["dhanClientId"], "1000000009");
    assert_eq!(body["correlationId"], "2026-09-23-000001-e0");
    assert_eq!(body["transactionType"], "BUY");
    assert_eq!(body["exchangeSegment"], "NSE_FNO");
    assert_eq!(body["productType"], "MARGIN");
    assert_eq!(body["orderType"], "LIMIT");
    assert_eq!(body["validity"], "DAY");
    assert_eq!(body["securityId"], "70001");
    assert_eq!(body["quantity"], 100);
    assert_eq!(body["price"], 350.05);

    let object = body.as_object().expect("the body is an object");
    assert_eq!(
        object.len(),
        10,
        "an unused field sent as zero is a value the broker may validate: {object:?}"
    );
}

#[test]
fn every_envelope_the_profile_allows_reaches_the_wire_uppercased() {
    for (product, expected) in [
        (ProductKind::Margin, "MARGIN"),
        (ProductKind::Intraday, "INTRADAY"),
    ] {
        let body = sent(
            &Envelope {
                product,
                ..envelope()
            },
            &leg(),
        );
        assert_eq!(body["productType"], expected);
    }
    let body = sent(
        &Envelope {
            order_type: OrderType::Limit,
            ..envelope()
        },
        &leg(),
    );
    assert_eq!(body["orderType"], "LIMIT");
    let drained = sent_as(
        &Envelope {
            order_type: OrderType::Market,
            ..envelope()
        },
        Kind::Drain,
        &leg(),
    );
    assert_eq!(drained["orderType"], "MARKET");
    for (validity, expected) in [(Validity::Day, "DAY"), (Validity::Ioc, "IOC")] {
        let body = sent(
            &Envelope {
                validity,
                ..envelope()
            },
            &leg(),
        );
        assert_eq!(body["validity"], expected);
    }
    let body = sent(
        &envelope(),
        &Leg {
            side: Side::Sell,
            ..leg()
        },
    );
    assert_eq!(body["transactionType"], "SELL");
}

#[test]
fn a_price_reaches_the_wire_as_the_exact_paise_it_was_priced_at() {
    for paise in [1_i64, 5, 99, 100, 505, 334_580, 99_999_999, 100_000_000] {
        let body = sent(
            &envelope(),
            &Leg {
                limit_units: paise * 1_000,
                ..leg()
            },
        );
        let text = body["price"].to_string();
        let decimals = text.split_once('.').map_or(0, |(_, tail)| tail.len());
        assert!(
            decimals <= 2,
            "{paise} paise serialised as {text}, which is finer than the wire carries"
        );
        let read: f64 = text.parse().expect("the price reads back as a number");
        assert_eq!(
            (read * 100.0).round() as i64,
            paise,
            "{paise} paise did not survive the round trip as {text}"
        );
    }
}

#[test]
fn a_limit_finer_than_one_paise_is_refused_rather_than_rounded() {
    let refusal = place(
        "1000000009",
        &envelope(),
        Kind::Entry,
        &Leg {
            limit_units: 35_005_001,
            ..leg()
        },
        "2026-09-23-000001-e0",
    )
    .expect_err("a sub-paise limit cannot be sent");
    assert_eq!(refusal, Refusal::SubPaiseLimit(35_005_001));
    assert!(refusal.describe().contains("finer than one paise"));
}

#[test]
fn an_index_has_no_orderable_instrument() {
    let refusal = place(
        "1000000009",
        &Envelope {
            segment: ExchangeSegment::IdxI,
            ..envelope()
        },
        Kind::Entry,
        &leg(),
        "2026-09-23-000001-e0",
    )
    .expect_err("an index segment cannot carry an order");
    assert_eq!(refusal, Refusal::Segment(ExchangeSegment::IdxI));

    for segment in [
        ExchangeSegment::NseFno,
        ExchangeSegment::BseFno,
        ExchangeSegment::NseEq,
        ExchangeSegment::BseEq,
        ExchangeSegment::McxComm,
    ] {
        let body = sent(
            &Envelope {
                segment,
                ..envelope()
            },
            &leg(),
        );
        assert_eq!(body["exchangeSegment"], segment.as_str());
    }
}

#[test]
fn a_correlation_id_is_held_to_the_thirty_characters_the_broker_documents() {
    assert!(check_correlation("2026-09-23-000001-e0").is_ok());
    assert!(check_correlation(&"a".repeat(MAX_CORRELATION_CHARS)).is_ok());
    assert_eq!(
        check_correlation(&"a".repeat(MAX_CORRELATION_CHARS + 1)),
        Err(Refusal::CorrelationLength(MAX_CORRELATION_CHARS + 1))
    );
    assert_eq!(check_correlation(""), Err(Refusal::CorrelationLength(0)));
    for (id, offending) in [
        ("2026-09-23/000001-e0", '/'),
        ("2026-09-23-000001-e0!", '!'),
        ("box|2026", '|'),
        ("₹-000001", '₹'),
    ] {
        assert_eq!(
            check_correlation(id),
            Err(Refusal::CorrelationCharacter(offending)),
            "{id} should have been refused"
        );
    }
    assert!(check_correlation("box 1_2-3").is_ok());
}

#[test]
fn nothing_meaningless_reaches_the_broker() {
    let attempts = [
        (
            Leg {
                quantity_units: 0,
                ..leg()
            },
            Refusal::Quantity,
        ),
        (
            Leg {
                security_id: 0,
                ..leg()
            },
            Refusal::SecurityId(0),
        ),
        (
            Leg {
                limit_units: 0,
                ..leg()
            },
            Refusal::Limit(0),
        ),
        (
            Leg {
                limit_units: -35_005_000,
                ..leg()
            },
            Refusal::Limit(-35_005_000),
        ),
        (
            Leg {
                limit_units: 100_000_001_000,
                ..leg()
            },
            Refusal::Limit(100_000_001_000),
        ),
    ];
    for (leg, expected) in attempts {
        let refusal = place(
            "1000000009",
            &envelope(),
            Kind::Entry,
            &leg,
            "2026-09-23-000001-e0",
        )
        .expect_err("the leg should have been refused");
        assert_eq!(refusal, expected);
        assert!(!refusal.describe().is_empty());
    }
}

#[test]
fn a_market_order_is_refused_for_everything_but_a_drain_exit() {
    let market = Envelope {
        order_type: OrderType::Market,
        ..envelope()
    };
    for kind in [Kind::Entry, Kind::Exit] {
        let refusal = place("1000000009", &market, kind, &leg(), "2026-09-23-000001-e0")
            .expect_err("a market order must be refused here");
        assert_eq!(refusal, Refusal::MarketOrder(kind));
        let detail = refusal.describe();
        assert!(detail.contains("drain exit"), "{detail}");
        assert!(
            detail.contains(if kind == Kind::Entry {
                "an entry"
            } else {
                "an exit on its merits"
            }),
            "the refusal has to say which one it refused: {detail}"
        );
    }
    assert!(
        place(
            "1000000009",
            &market,
            Kind::Drain,
            &leg(),
            "2026-09-23-000001-e0"
        )
        .is_ok(),
        "a drain closes at whatever the market gives, which is what a market order is for"
    );
    for kind in [Kind::Entry, Kind::Exit, Kind::Drain] {
        assert!(
            place(
                "1000000009",
                &envelope(),
                kind,
                &leg(),
                "2026-09-23-000001-e0"
            )
            .is_ok(),
            "a limit order is allowed everywhere"
        );
    }
}

#[test]
fn the_kind_and_the_order_type_an_exit_reason_produces_are_always_placeable() {
    use crate::box_arbitrage::execution::plan::exit_order_type;

    let envelope = envelope();
    let leg = Leg {
        side: Side::Sell,
        security_id: 70_001,
        limit_units: 35_000_000,
        quantity_units: 100,
    };

    for reason in [
        ExitReason::EdgeConverged,
        ExitReason::ProfitCapture,
        ExitReason::ExpirySafety,
        ExitReason::Drain,
        ExitReason::Manual,
    ] {
        for (configured, stock_option) in [
            (OrderType::Limit, false),
            (OrderType::Limit, true),
            (OrderType::AggressiveLimit, false),
            (OrderType::AggressiveLimit, true),
        ] {
            let paired = Envelope {
                order_type: exit_order_type(reason, configured, stock_option),
                ..envelope
            };
            assert!(
                place("DHANCLIENTID", &paired, Kind::for_exit(reason), &leg, "x-1").is_ok(),
                "{} is journaled as an order type its own kind refuses",
                reason.label()
            );
        }
    }
}

#[test]
fn only_a_drain_on_an_index_option_reaches_the_market() {
    use crate::box_arbitrage::execution::plan::exit_order_type;

    assert_eq!(
        exit_order_type(ExitReason::Drain, OrderType::Limit, false),
        OrderType::Market
    );
    assert_eq!(
        exit_order_type(ExitReason::Drain, OrderType::Limit, true),
        OrderType::Limit,
        "a stock option drains at a limit, because a market order there may be refused"
    );
    assert_eq!(
        exit_order_type(ExitReason::Drain, OrderType::AggressiveLimit, true),
        OrderType::AggressiveLimit
    );
    assert_eq!(Kind::for_exit(ExitReason::Drain), Kind::Drain);
    for stock_option in [false, true] {
        assert_eq!(
            exit_order_type(ExitReason::Manual, OrderType::Market, stock_option),
            OrderType::Limit,
            "the operator's exit never goes to market, on an index option or a stock one"
        );
    }
    assert_eq!(
        Kind::for_exit(ExitReason::Manual),
        Kind::Exit,
        "a manual exit is an exit, not a drain, so it may not take a market order"
    );
    for reason in [
        ExitReason::EdgeConverged,
        ExitReason::ProfitCapture,
        ExitReason::ExpirySafety,
        ExitReason::Manual,
    ] {
        for stock_option in [false, true] {
            assert_eq!(
                exit_order_type(reason, OrderType::Limit, stock_option),
                OrderType::Limit
            );
            assert_eq!(
                exit_order_type(reason, OrderType::AggressiveLimit, stock_option),
                OrderType::AggressiveLimit,
                "an economic exit prices the way the operator configured entries"
            );
        }
        assert_eq!(Kind::for_exit(reason), Kind::Exit);
    }
}

#[test]
fn a_market_drain_sends_a_zero_price_never_the_limit_it_journaled() {
    let market = Envelope {
        order_type: OrderType::Market,
        ..envelope()
    };

    let placed = place(
        "1000000009",
        &market,
        Kind::Drain,
        &leg(),
        "2026-09-23-000001-x0",
    )
    .expect("a drain may take a market order");
    let wire = serde_json::to_value(&placed).expect("it serialises");
    let limited = place(
        "1000000009",
        &envelope(),
        Kind::Drain,
        &leg(),
        "2026-09-23-000001-x0",
    )
    .expect("a limit drain is allowed");
    let limit_wire = serde_json::to_value(&limited).expect("it serialises");

    assert_eq!(wire["orderType"], "MARKET");
    assert_eq!(wire["price"], serde_json::json!(0.0));
    assert!(
        wire["quantity"].is_u64(),
        "quantity is a JSON number, not a string"
    );
    assert!(
        limit_wire["price"]
            .as_f64()
            .is_some_and(|price| price > 0.0)
    );
}
