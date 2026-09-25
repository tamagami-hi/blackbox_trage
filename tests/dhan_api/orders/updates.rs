use super::*;
use crate::dhan_api::orders::reply::Status;

#[test]
fn a_decimal_average_becomes_exact_price_units() {
    assert_eq!(price_units("351"), Some(35_100_000));
    assert_eq!(price_units("351.05"), Some(35_105_000));
    assert_eq!(price_units("1917.45"), Some(191_745_000));
    assert_eq!(price_units("11.03"), Some(1_103_000));
    assert_eq!(price_units("0"), Some(0), "an unexecuted order reads 0");
    assert_eq!(price_units("0.00001"), Some(1));
    assert_eq!(price_units("12.3400000"), Some(1_234_000));
}

#[test]
fn a_price_finer_than_the_money_units_or_not_a_price_is_refused_rather_than_rounded() {
    for text in [
        "12.000001",
        "1e3",
        "-5",
        "",
        ".5",
        "12.",
        "12.3.4",
        "abc",
        "NaN",
    ] {
        let read = price_units(text);
        if text == "12." {
            assert_eq!(read, Some(1_200_000), "a trailing point is a whole number");
            continue;
        }
        assert_eq!(read, None, "{text:?} read as {read:?}");
    }
}

#[test]
fn the_documented_postback_reads_its_fill_and_no_average() {
    let body = serde_json::json!({
        "dhanClientId": "1000000003",
        "orderId": "112111182198",
        "correlationId": "2026-09-23-000001-e0",
        "orderStatus": "PART_TRADED",
        "quantity": 100,
        "price": 351.05,
        "filled_qty": 60,
        "omsErrorCode": null,
        "omsErrorDescription": null,
    })
    .to_string();

    let update = read_postback(&body).expect("the postback names an order");

    assert_eq!(update.source, Source::Postback);
    assert_eq!(update.order_id, "112111182198");
    assert_eq!(update.correlation.as_deref(), Some("2026-09-23-000001-e0"));
    assert_eq!(update.stated, Stated::Known(Status::PartTraded));
    assert_eq!(update.quantity_units, Some(100));
    assert_eq!(update.filled_units, Some(60));
    assert_eq!(
        update.average_price_units, None,
        "the order's limit price is not an average, so a postback never prices a fill"
    );
    assert_eq!(update.reason_text(), None);
}

#[test]
fn a_rejected_postback_carries_its_oms_reason() {
    let body = r#"{"orderId":"7","orderStatus":"REJECTED","filled_qty":0,
                   "omsErrorCode":"16387","omsErrorDescription":"RMS: margin exceeds"}"#;
    let update = read_postback(body).expect("the postback names an order");
    assert!(update.stated.rejected());
    assert_eq!(
        update.reason_text().as_deref(),
        Some("16387: RMS: margin exceeds")
    );
    assert!(update.describe().contains("16387"));
}

#[test]
fn a_postback_that_names_no_order_is_not_an_update() {
    for body in ["", "not json", "[]", "{}", r#"{"orderStatus":"TRADED"}"#] {
        assert_eq!(read_postback(body), None, "{body:?}");
    }
}

const DOCUMENTED_ALERT: &str = r#"{
  "Data": {
    "Exchange": "NSE", "Segment": "D", "SecurityId": "52175", "ClientId": "1000000003",
    "ExchOrderNo": "1400000000404591", "OrderNo": "1124091136546", "Product": "M",
    "TxnType": "B", "OrderType": "LMT", "Validity": "DAY", "RemainingQuantity": 45,
    "Quantity": 75, "TradedQty": 30, "Price": 7.35, "TradedPrice": 7.3,
    "AvgTradedPrice": 7.3, "ReasonDescription": "CONFIRMED", "Status": "Part_Traded",
    "CorrelationId": "2026-09-23-000001-e0"
  },
  "Type": "order_alert"
}"#;

#[test]
fn the_order_stream_alert_reads_its_integers_and_its_decimal_average() {
    let Streamed::Update(update) = read_stream(DOCUMENTED_ALERT) else {
        panic!("an order alert is an update");
    };
    assert_eq!(update.source, Source::Stream);
    assert_eq!(update.order_id, "1124091136546");
    assert_eq!(update.correlation.as_deref(), Some("2026-09-23-000001-e0"));
    assert_eq!(update.stated, Stated::Known(Status::PartTraded));
    assert_eq!(update.quantity_units, Some(75));
    assert_eq!(update.filled_units, Some(30));
    assert_eq!(update.average_price_units, Some(730_000));
    assert_eq!(update.reason.as_deref(), Some("CONFIRMED"));
}

#[test]
fn a_message_that_is_not_an_order_alert_is_passed_over_and_a_broken_one_is_reported() {
    assert_eq!(read_stream(r#"{"Type":"heartbeat"}"#), Streamed::Other);
    assert!(matches!(read_stream("not json"), Streamed::Unreadable(_)));
    assert!(matches!(
        read_stream(r#"{"Type":"order_alert","Data":{"Status":"Traded"}}"#),
        Streamed::Unreadable(_)
    ));
}

const LIVE_ALERT: &str = r#"{"Data":{"exchange":"NSE","segment":"D","source":"P","securityId":"94240","clientId":"1000000001","exchOrderNo":"2700000191380719","orderNo":"322260925334412","product":"I","txnType":"B","orderType":"LMT","validity":"DAY","remainingQuantity":0,"quantity":400,"tradedQty":400,"price":31.55,"tradedPrice":31.55,"avgTradedPrice":31.55,"status":"Traded","reasonDescription":"TRADE CONFIRMED","correlationId":"2026-09-25-000108-e0"},"Type":"order_alert"}"#;

#[test]
fn the_live_alert_reads_with_the_camel_case_keys_dhan_actually_sends() {
    let Streamed::Update(update) = read_stream(LIVE_ALERT) else {
        panic!("the first live alerts on 2026-09-25 were refused for the documented capitals");
    };
    assert_eq!(update.order_id, "322260925334412");
    assert_eq!(update.correlation.as_deref(), Some("2026-09-25-000108-e0"));
    assert_eq!(update.stated, Stated::Known(Status::Traded));
    assert_eq!(update.quantity_units, Some(400));
    assert_eq!(update.filled_units, Some(400));
    assert_eq!(update.average_price_units, Some(3_155_000));
}
