use std::sync::{Arc, Mutex};

use axum::Router;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{delete, post};

use super::*;
use crate::common::depth::Side;
use crate::control::profiles::{OrderType, ProductKind, Validity};
use crate::dhan::instruments::segments::ExchangeSegment;
use crate::dhan::orders::request::{Envelope, Kind, Leg, place};

type Seen = Arc<Mutex<Vec<(String, String, String)>>>;

async fn placed(
    State(seen): State<Seen>,
    headers: HeaderMap,
    body: String,
) -> (StatusCode, String) {
    let token = headers
        .get("access-token")
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
        .to_owned();
    seen.lock()
        .expect("unpoisoned")
        .push(("POST".to_owned(), token, body.clone()));
    if body.contains("-e1") {
        return (
            StatusCode::TOO_MANY_REQUESTS,
            r#"{"errorType":"Rate_Limit","errorCode":"DH-904","errorMessage":"Too many requests"}"#
                .to_owned(),
        );
    }
    (
        StatusCode::OK,
        r#"{"orderId":"112111182198","orderStatus":"PENDING"}"#.to_owned(),
    )
}

async fn withdrawn(State(seen): State<Seen>, Path(order_id): Path<String>) -> (StatusCode, String) {
    seen.lock()
        .expect("unpoisoned")
        .push(("DELETE".to_owned(), order_id.clone(), String::new()));
    (
        StatusCode::ACCEPTED,
        format!(r#"{{"orderId":"{order_id}","orderStatus":"CANCELLED"}}"#),
    )
}

async fn mock_dhan() -> (String, Seen) {
    let seen: Seen = Arc::default();
    let app = Router::new()
        .route("/orders", post(placed))
        .route("/orders/{order_id}", delete(withdrawn))
        .with_state(Arc::clone(&seen));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("a port");
    let base = format!("http://{}", listener.local_addr().expect("an address"));
    drop(tokio::spawn(async move {
        drop(axum::serve(listener, app).await);
    }));
    (base, seen)
}

fn placement(correlation: &str) -> Placement {
    place(
        "1000000003",
        &Envelope {
            segment: ExchangeSegment::NseFno,
            product: ProductKind::Margin,
            order_type: OrderType::Limit,
            validity: Validity::Day,
        },
        Kind::Entry,
        &Leg {
            side: Side::Buy,
            security_id: 70_001,
            limit_units: 35_105_000,
            quantity_units: 75,
        },
        correlation,
    )
    .expect("the placement builds")
}

#[tokio::test]
async fn a_placement_goes_out_as_numbers_and_comes_back_as_the_broker_s_order() {
    let (base, seen) = mock_dhan().await;
    let desk = OrderDesk::new("1000000003", "test-token", &base).expect("the desk builds");
    let pacer = crate::dhan::fixtures::idle();

    let outcome = desk.place(&placement("2026-09-23-000001-e0"), &pacer).await;

    let Outcome::Accepted { order_id, .. } = outcome else {
        panic!("a 200 naming an order is accepted, not {outcome:?}");
    };
    assert_eq!(order_id, "112111182198");
    let (method, token, body) = seen.lock().expect("unpoisoned")[0].clone();
    assert_eq!(method, "POST");
    assert_eq!(token, "test-token");
    let sent: serde_json::Value = serde_json::from_str(&body).expect("json");
    assert_eq!(sent["quantity"], serde_json::json!(75));
    assert_eq!(sent["price"], serde_json::json!(351.05));
    assert_eq!(sent["correlationId"], "2026-09-23-000001-e0");
    assert_eq!(sent["transactionType"], "BUY");
}

#[tokio::test]
async fn a_rate_limited_placement_is_a_rejection_that_names_its_code() {
    let (base, _) = mock_dhan().await;
    let desk = OrderDesk::new("1000000003", "test-token", &base).expect("the desk builds");
    let pacer = crate::dhan::fixtures::idle();

    let outcome = desk.place(&placement("2026-09-23-000001-e1"), &pacer).await;

    let Outcome::Rejected { order_id, code, .. } = outcome else {
        panic!("a 429 with an error envelope is a refusal, not {outcome:?}");
    };
    assert_eq!(order_id, None);
    assert_eq!(code.as_deref(), Some("DH-904"));
}

#[tokio::test]
async fn a_cancel_withdraws_the_remainder_and_reports_it_cancelled() {
    let (base, seen) = mock_dhan().await;
    let desk = OrderDesk::new("1000000003", "test-token", &base).expect("the desk builds");
    let pacer = crate::dhan::fixtures::idle();

    let withdrawal = desk.cancel("112111182198", &pacer).await;

    assert_eq!(
        withdrawal,
        Withdrawal::Cancelled {
            order_id: "112111182198".to_owned()
        }
    );
    assert_eq!(seen.lock().expect("unpoisoned")[0].0, "DELETE");
}

#[tokio::test]
async fn a_placement_that_never_reaches_the_broker_is_unknown_not_refused() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("a port");
    let base = format!("http://{}", listener.local_addr().expect("an address"));
    drop(tokio::spawn(async move {
        while let Ok((connection, _)) = listener.accept().await {
            drop(connection);
        }
    }));
    let desk = OrderDesk::new("1000000003", "test-token", &base).expect("the desk builds");
    let pacer = crate::dhan::fixtures::idle();

    let outcome = desk.place(&placement("2026-09-23-000001-e0"), &pacer).await;

    assert!(
        matches!(outcome, Outcome::Unknown { .. }),
        "a failed call may still have placed the order, so it is {outcome:?}"
    );
}

#[test]
fn only_a_confirmed_cancellation_reads_as_cancelled() {
    assert_eq!(
        read_withdrawal(202, r#"{"orderId":"1","orderStatus":"CANCELLED"}"#),
        Withdrawal::Cancelled {
            order_id: "1".to_owned()
        }
    );
    assert!(matches!(
        read_withdrawal(400, r#"{"errorCode":"DH-906","errorMessage":"already traded"}"#),
        Withdrawal::Refused(detail) if detail.contains("already traded")
    ));
    for (status, body) in [
        (202, r#"{"orderId":"1","orderStatus":"PENDING"}"#),
        (500, r#"{"errorMessage":"try again"}"#),
        (202, ""),
    ] {
        assert!(
            matches!(read_withdrawal(status, body), Withdrawal::Unknown(_)),
            "HTTP {status} {body:?} does not confirm a cancel"
        );
    }
}
