use super::*;

use crate::box_arbitrage::execution::line::{UpdateLine, detached};

fn traded_postback() -> String {
    serde_json::json!({
        "orderId": "112111182198",
        "correlationId": "2026-09-30-000001-e0",
        "orderStatus": "TRADED",
        "quantity": 75,
        "filled_qty": 75,
    })
    .to_string()
}

#[tokio::test]
async fn a_postback_is_kept_as_evidence_and_never_reaches_the_executioner() {
    let engine = EngineState::new();
    let (updates, mut lane) = UpdateLine::new();
    engine.attach_execution(detached(), updates);

    let answer = receive(
        &engine,
        traded_postback(),
        Some("203.0.113.9".to_owned()),
        |body, _| async move {
            Ok(postback::Stored {
                day: "2026-09-30".to_owned(),
                bytes: body.len(),
            })
        },
    )
    .await;

    assert_eq!(
        answer.status(),
        StatusCode::OK,
        "Dhan is told it was stored"
    );
    assert!(
        lane.try_recv().is_err(),
        "an unauthenticated postback must not act on the book (A1); the order-update socket does"
    );
}
