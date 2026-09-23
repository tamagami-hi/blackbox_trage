use super::*;
use crate::dhan_api::orders::reads::read_trades;

fn rows(body: &str) -> Vec<TradeRow> {
    read_trades(200, body).expect("the fixture reads")
}

#[test]
fn a_trade_id_that_repeats_its_order_id_cannot_deduplicate_a_fill() {
    assert_eq!(identity(&[]), Identity::NoRows);

    let vendor_sample = rows(
        r#"[{"orderId":"112111182045","exchangeOrderId":"15112111182045",
             "exchangeTradeId":"15112111182045","tradedQuantity":40}]"#,
    );
    let Identity::Unsafe(counted) = identity(&vendor_sample) else {
        panic!("a trade id equal to its own order id is not a fill identity");
    };
    assert!(counted.contains("0 distinguishable"), "{counted}");

    let repeated = rows(
        r#"[{"orderId":"1","exchangeTradeId":"9","tradedQuantity":40},
            {"orderId":"1","exchangeTradeId":"9","tradedQuantity":60}]"#,
    );
    assert!(
        matches!(identity(&repeated), Identity::Unsafe(_)),
        "two rows sharing a trade id would dedupe a real second fill away"
    );

    let missing = rows(r#"[{"orderId":"1","tradedQuantity":40}]"#);
    assert!(
        matches!(identity(&missing), Identity::Unsafe(_)),
        "a row with no trade id at all cannot be deduplicated either"
    );

    let usable = rows(
        r#"[{"orderId":"1","exchangeOrderId":"2","exchangeTradeId":"3","tradedQuantity":40},
            {"orderId":"1","exchangeOrderId":"2","exchangeTradeId":"4","tradedQuantity":60}]"#,
    );
    let Identity::Usable(counted) = identity(&usable) else {
        panic!("distinct ids distinct from the order id are usable");
    };
    assert!(counted.contains("2 distinct"), "{counted}");
}
