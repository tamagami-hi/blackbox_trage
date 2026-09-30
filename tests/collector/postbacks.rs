use super::*;

use crate::box_arbitrage::execution::postback::line;

#[test]
fn a_postback_reads_its_order_identity_as_text() {
    let body = serde_json::json!({
        "orderId": "112111182198",
        "correlationId": "2026-09-23-000001-e0",
        "orderStatus": "TRADED",
        "price": 351.05,
    })
    .to_string();
    let journal = line(&body, Some("203.0.113.9"), 1_790_000_000_000);

    let read = read(&journal, &Legs::new());

    assert_eq!(read.total, 1);
    assert_eq!(read.unreadable, 0);
    let row = &read.rows[0];
    assert_eq!(row.order_id.as_deref(), Some("112111182198"));
    assert_eq!(row.correlation_id.as_deref(), Some("2026-09-23-000001-e0"));
    assert_eq!(row.status.as_deref(), Some("TRADED"));
    assert_eq!(row.received_at_ms, Some(1_790_000_000_000));
    assert_eq!(row.source.as_deref(), Some("203.0.113.9"));
}

#[test]
fn a_body_that_is_not_json_is_kept_and_counted_rather_than_dropped() {
    let journal = [
        line("not json at all", None, 1),
        "a torn line with no envelope\n".to_owned(),
        line("{\"orderId\":7}", None, 3),
    ]
    .concat();

    let read = read(&journal, &Legs::new());

    assert_eq!(read.total, 3);
    assert_eq!(read.unreadable, 2);
    assert_eq!(read.rows[0].order_id.as_deref(), Some("7"), "newest first");
    assert!(read.rows.iter().any(|row| row.body == "not json at all"));
}

#[test]
fn only_the_newest_postbacks_are_published() {
    let journal: String = (0..PUBLISHED_POSTBACKS + 5)
        .map(|at| line("{}", None, at as i64))
        .collect();

    let read = read(&journal, &Legs::new());

    assert_eq!(read.total, PUBLISHED_POSTBACKS + 5);
    assert_eq!(read.rows.len(), PUBLISHED_POSTBACKS);
    assert_eq!(
        read.rows[0].received_at_ms,
        Some((PUBLISHED_POSTBACKS + 4) as i64)
    );
}

#[test]
fn a_postback_is_read_into_dhans_documented_fields_every_one_optional() {
    let body = serde_json::json!({
        "orderId": "112111182198",
        "correlationId": "2026-09-23-000001-e1",
        "orderStatus": "PART_TRADED",
        "transactionType": "BUY",
        "tradingSymbol": "NIFTY",
        "drvStrikePrice": 25_100,
        "drvOptionType": "CALL",
        "drvExpiryDate": "2026-10-06",
        "quantity": "75",
        "filled_qty": 50,
        "price": 351.05,
        "averageTradedPrice": "350.90",
        "omsErrorDescription": "",
    })
    .to_string();
    let legs = Legs::from([(
        "2026-09-23-000001-e1".to_owned(),
        DispatchedLeg {
            intent: "2026-09-23-000001".to_owned(),
            leg: "entry K2 CE".to_owned(),
        },
    )]);

    let parsed = read(&line(&body, None, 1), &legs);
    let row = &parsed.rows[0];

    assert_eq!(row.box_intent.as_deref(), Some("2026-09-23-000001"));
    assert_eq!(row.leg.as_deref(), Some("entry K2 CE"));
    assert_eq!(row.contract.as_deref(), Some("NIFTY 25100 CALL 2026-10-06"));
    assert_eq!(row.side.as_deref(), Some("BUY"));
    assert_eq!(row.status.as_deref(), Some("PART_TRADED"));
    assert_eq!(
        row.quantity.as_deref(),
        Some("75"),
        "a string or a number reads alike"
    );
    assert_eq!(row.filled.as_deref(), Some("50"));
    assert_eq!(row.price.as_deref(), Some("351.05"));
    assert_eq!(row.average.as_deref(), Some("350.90"));
    assert_eq!(row.error, None, "an empty error is no error");

    let bare = read(&line("{\"orderId\":7}", None, 2), &legs);
    let row = &bare.rows[0];
    assert!(row.readable);
    assert_eq!(
        (
            row.box_intent.clone(),
            row.contract.clone(),
            row.side.clone()
        ),
        (None, None, None),
        "a body without the fields reads as absent, never as a failure"
    );
}
