use super::*;
use crate::dhan_api::orders::reply::Status;

const DOCUMENTED_ROW: &str = r#"{
    "dhanClientId": "1000000003",
    "orderId": "112111182198",
    "correlationId": "2026-09-23-000001-e0",
    "orderStatus": "PART_TRADED",
    "transactionType": "BUY",
    "exchangeSegment": "NSE_FNO",
    "productType": "MARGIN",
    "orderType": "LIMIT",
    "validity": "DAY",
    "securityId": "70001",
    "quantity": 100,
    "disclosedQuantity": 0,
    "price": 351.0,
    "omsErrorCode": null,
    "omsErrorDescription": null,
    "remainingQuantity": 40,
    "averageTradedPrice": 351,
    "filledQty": 60
}"#;

fn state(body: &str) -> OrderState {
    match read_order(200, body) {
        Found::Order(state) => *state,
        other => panic!("expected an order, got {other:?}"),
    }
}

#[test]
fn the_documented_order_row_reads_every_field_reconciliation_needs() {
    let found = state(DOCUMENTED_ROW);
    assert_eq!(found.order_id, "112111182198");
    assert_eq!(found.correlation.as_deref(), Some("2026-09-23-000001-e0"));
    assert_eq!(found.stated, Stated::Known(Status::PartTraded));
    assert_eq!(found.requested_units, Some(100));
    assert_eq!(found.filled_units, Some(60));
    assert_eq!(found.remaining_units, Some(40));
    assert_eq!(
        found.average_price_units,
        Some(35_100_000),
        "averageTradedPrice is a decimal whatever the table says (handoff §6g row 3); 351 is \
         ₹351.00 in price units"
    );
    assert_eq!(found.refusal(), None, "a null oms error is not a refusal");
}

#[test]
fn a_fractional_average_reads_as_exact_money_and_an_unreadable_one_as_none() {
    let fractional =
        state(r#"{"orderId":"1","orderStatus":"TRADED","averageTradedPrice":1917.45}"#);
    assert_eq!(fractional.average_price_units, Some(191_745_000));
    let text = state(r#"{"orderId":"1","orderStatus":"TRADED","averageTradedPrice":"106.49"}"#);
    assert_eq!(text.average_price_units, Some(10_649_000));
    let unreadable = state(r#"{"orderId":"1","orderStatus":"TRADED","averageTradedPrice":"n/a"}"#);
    assert_eq!(
        unreadable.average_price_units, None,
        "an average that will not parse is unknown, never zero"
    );
}

#[test]
fn a_quantity_reads_whether_it_arrives_as_a_number_or_a_string() {
    let stringly = r#"{"orderId": "1", "quantity": "100", "filledQty": "60",
                       "remainingQuantity": "40", "orderStatus": "PENDING"}"#;
    let found = state(stringly);
    assert_eq!(found.requested_units, Some(100));
    assert_eq!(found.filled_units, Some(60));
    assert_eq!(found.remaining_units, Some(40));

    let unstated = state(r#"{"orderId": "1", "orderStatus": "TRANSIT"}"#);
    assert_eq!(unstated.requested_units, None);
    assert_eq!(
        unstated.filled_units, None,
        "absent is unstated, never zero"
    );
    assert!(unstated.describe().contains("unstated"));
}

#[test]
fn the_oms_pair_is_the_rejection_reason_and_reaches_the_description() {
    let rejected = r#"{"orderId": "1", "orderStatus": "REJECTED",
                       "omsErrorCode": "DH-9999",
                       "omsErrorDescription": "insufficient margin"}"#;
    let found = state(rejected);
    assert_eq!(found.stated, Stated::Known(Status::Rejected));
    let refusal = found.refusal().expect("a rejected order says why");
    assert_eq!(found.oms_code.as_deref(), Some("DH-9999"));
    assert!(refusal.contains("DH-9999"), "{refusal}");
    assert!(refusal.contains("insufficient margin"), "{refusal}");
    assert!(found.describe().contains("refused"));
}

#[test]
fn nothing_unreadable_is_ever_read_as_absent() {
    for (status, body) in [
        (200, ""),
        (200, "not json"),
        (200, "{}"),
        (200, r#"{"orderStatus": "PENDING"}"#),
        (200, r#"[]"#),
        (200, r#"[{"orderId":"1"},{"orderId":"2"}]"#),
        (
            404,
            r#"{"errorCode":"DH-905","errorMessage":"no such order"}"#,
        ),
        (500, r#"{"errorMessage":"try again"}"#),
        (429, ""),
    ] {
        let found = read_order(status, body);
        assert!(
            matches!(found, Found::Unknown(_)),
            "HTTP {status} {body:?} read as {found:?}; a failed lookup is not evidence that an \
             order was never taken"
        );
        assert!(found.describe().contains("unknown"));
    }

    let single = r#"[{"orderId":"1","orderStatus":"PENDING"}]"#;
    assert!(
        matches!(read_order(200, single), Found::Order(_)),
        "a one-row array is the same answer as one object"
    );
}

#[test]
fn a_four_oh_four_carries_its_reason_into_the_unknown() {
    let Found::Unknown(detail) = read_order(
        404,
        r#"{"errorCode":"DH-905","errorMessage":"no such order"}"#,
    ) else {
        panic!("a 404 is unknown, not absent");
    };
    assert!(detail.contains("404"), "{detail}");
    assert!(detail.contains("no such order"), "{detail}");
}

#[test]
fn absence_is_concluded_from_a_whole_book_and_nowhere_else() {
    let book = read_book(200, &format!("[{DOCUMENTED_ROW}]")).expect("the book reads");
    assert_eq!(book.len(), 1);

    assert_eq!(
        locate(&book, "2026-09-23-000001-e0"),
        Found::Order(Box::new(book[0].clone()))
    );
    assert_eq!(
        locate(&book, "2026-09-23-000001-e1"),
        Found::Absent,
        "the day's whole book not naming a tag is the only evidence it was never taken"
    );
    assert_eq!(
        locate(&[], "2026-09-23-000001-e1"),
        Found::Absent,
        "an empty book is still a complete book"
    );
    assert!(Found::Absent.describe().contains("whole day's book"));
}

#[test]
fn a_book_that_will_not_read_is_an_error_rather_than_an_empty_book() {
    for (status, body) in [
        (200, "not json"),
        (200, r#"{"orderId":"1"}"#),
        (500, "[]"),
        (200, ""),
    ] {
        assert!(
            read_book(status, body).is_err(),
            "HTTP {status} {body:?} must not read as a book with no orders in it"
        );
    }
    let rows = read_book(
        200,
        r#"[{"orderId":"1","orderStatus":"PENDING"},{"noOrderId":true}]"#,
    )
    .expect("the list reads");
    assert_eq!(
        rows.len(),
        1,
        "a row without an order id names no order and is skipped, not guessed at"
    );
}

#[test]
fn the_documented_trade_row_reads_and_its_price_stays_text() {
    let body = r#"[{
        "dhanClientId": "1000000009",
        "orderId": "112111182045",
        "exchangeOrderId": "15112111182045",
        "exchangeTradeId": "15112111182045",
        "transactionType": "BUY",
        "tradedQuantity": 40,
        "tradedPrice": 3345.8,
        "exchangeTime": "2021-11-25 17:35:12"
    }]"#;
    let rows = read_trades(200, body).expect("the trade book reads");
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].order_id.as_deref(), Some("112111182045"));
    assert_eq!(rows[0].quantity_units, Some(40));
    assert_eq!(
        rows[0].price_text.as_deref(),
        Some("3345.8"),
        "a traded price is carried as text until a live capture says it can be money"
    );
    assert!(
        !rows[0].identifies_itself(),
        "the vendor's own sample gives exchangeTradeId the same value as exchangeOrderId, so \
         this sample cannot deduplicate a fill"
    );

    let distinct = r#"[{"orderId":"1","exchangeOrderId":"2","exchangeTradeId":"3",
                        "tradedQuantity":40,"tradedPrice":"3345.80"}]"#;
    let rows = read_trades(200, distinct).expect("the trade book reads");
    assert!(rows[0].identifies_itself());
    assert_eq!(rows[0].price_text.as_deref(), Some("3345.80"));
}

#[test]
fn a_trade_book_that_will_not_read_is_never_an_empty_fill_set() {
    for (status, body) in [(200, ""), (200, "not json"), (503, "[]"), (401, "")] {
        assert!(
            read_trades(status, body).is_err(),
            "HTTP {status} {body:?} must not read as an order that filled nothing"
        );
    }
}

async fn mock_broker(
    replies: Vec<(&'static str, u16, &'static str)>,
) -> (String, tokio::task::JoinHandle<()>) {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let task = tokio::spawn(async move {
        for (expected_path, status, body) in replies {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut buffer = [0; 4096];
            let size = socket.read(&mut buffer).await.unwrap();
            let request = std::str::from_utf8(&buffer[..size]).unwrap();
            assert!(
                request.starts_with(&format!("GET {expected_path} HTTP/1.1")),
                "the reader asked for the wrong path: {request}"
            );
            assert!(
                request.contains("access-token: test-token\r\n"),
                "every read carries the session token: {request}"
            );
            assert!(
                request.contains("client-id: 1000000003\r\n"),
                "every read names the account: {request}"
            );
            let reply = format!(
                "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\
                 Connection: close\r\n\r\n{body}",
                body.len()
            );
            socket.write_all(reply.as_bytes()).await.unwrap();
        }
    });
    (base, task)
}

#[tokio::test]
async fn every_read_reaches_its_documented_path_through_the_pacer() {
    let pacer = crate::dhan_api::fixtures::idle();
    let (base, task) = mock_broker(vec![
        (
            "/orders",
            200,
            r#"[{"orderId":"112111182198","correlationId":"2026-09-23-000001-e0","orderStatus":"PENDING","quantity":100,"filledQty":0,"remainingQuantity":100}]"#,
        ),
        (
            "/orders/112111182198",
            200,
            r#"{"orderId":"112111182198","orderStatus":"TRADED","quantity":100,"filledQty":100,"remainingQuantity":0}"#,
        ),
        (
            "/orders/external/2026-09-23-000001-e0",
            200,
            r#"{"orderId":"112111182198","correlationId":"2026-09-23-000001-e0","orderStatus":"TRADED"}"#,
        ),
        (
            "/trades/112111182198",
            200,
            r#"[{"orderId":"112111182198","exchangeOrderId":"15112111182198","exchangeTradeId":"77","tradedQuantity":100,"tradedPrice":351.0}]"#,
        ),
        ("/trades", 503, r#"{"errorMessage":"try again"}"#),
    ])
    .await;

    let reader = Reader::new("1000000003", "test-token", &base).expect("the reader builds");

    let (status, body) = reader
        .fetch("/orders", &pacer)
        .await
        .expect("the book reads");
    let book = read_book(status, &body).expect("the book parses");
    assert_eq!(book.len(), 1);
    assert_eq!(book[0].filled_units, Some(0));

    let Found::Order(by_id) = reader.by_order_id(&book[0].order_id, &pacer).await else {
        panic!("the single-order read must name the order");
    };
    assert_eq!(by_id.filled_units, Some(100));

    let tag = book[0].correlation.clone().expect("the row carries a tag");
    let Found::Order(by_tag) = reader.by_correlation(&tag, &pacer).await else {
        panic!("the external lookup must name the order");
    };
    assert_eq!(by_tag.order_id, "112111182198");

    let fills = reader
        .trades_of(&book[0].order_id, &pacer)
        .await
        .expect("the fills read");
    assert_eq!(fills.len(), 1);
    assert!(fills[0].identifies_itself());

    let (status, body) = reader
        .fetch("/trades", &pacer)
        .await
        .expect("the call returns");
    let refused = read_trades(status, &body).expect_err("a 503 is not an empty trade book");
    assert!(refused.contains("503"), "{refused}");

    task.await.expect("the mock served every request");
}
