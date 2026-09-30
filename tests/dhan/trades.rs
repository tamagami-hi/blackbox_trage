use super::*;

#[test]
fn a_trade_reads_its_order_and_each_charge_whether_a_number_or_a_string() {
    let body = serde_json::json!([
        {
            "orderId": "112111182198",
            "tradedQuantity": 75,
            "tradedPrice": 351.05,
            "brokerageCharges": 20,
            "stt": "39.5",
            "exchangeTransactionCharges": 9.21,
            "sebiTax": "0.03",
            "stampDuty": 0,
            "serviceTax": 5.26,
        },
        { "tradedQuantity": 10 },
    ])
    .to_string();

    let trades = read_trades(200, &body).expect("a list of trades reads");

    assert_eq!(
        trades.len(),
        1,
        "a row naming no order is not a trade to compare"
    );
    let charged = trades[0].charged;
    assert_eq!(trades[0].order_id, "112111182198");
    assert_eq!(charged.brokerage, Money::from_rupees(20));
    assert_eq!(charged.securities_transaction_tax, Money::from_paise(3_950));
    assert_eq!(charged.exchange_transaction, Money::from_paise(921));
    assert_eq!(charged.securities_board, Money::from_paise(3));
    assert_eq!(charged.stamp_duty, Money::ZERO);
    assert_eq!(charged.goods_and_services_tax, Money::from_paise(526));
}

#[test]
fn a_refusal_or_an_unreadable_reply_is_an_error_not_an_empty_day() {
    assert!(read_trades(401, "[]").is_err());
    assert!(read_trades(200, "not json").is_err());
    assert!(read_trades(200, "{\"status\":\"failure\"}").is_err());
    assert_eq!(read_trades(200, "[]"), Ok(Vec::new()));
    let wrapped = serde_json::json!({ "data": [{ "orderId": "7" }] }).to_string();
    assert_eq!(read_trades(200, &wrapped).map(|found| found.len()), Ok(1));
}
