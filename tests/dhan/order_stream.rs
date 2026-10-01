use std::sync::Arc;
use std::time::{Duration, Instant};

use futures_util::{SinkExt, StreamExt};
use tokio::net::TcpListener;
use tokio::sync::{mpsc, watch};
use tokio_tungstenite::accept_async;
use tokio_tungstenite::tungstenite::Message;

use super::*;

use crate::box_arbitrage::execution::orders::Exposure;
use crate::dhan::sockets::Socket;

const TAIL: Duration = Duration::from_millis(150);

#[test]
fn the_socket_opens_with_an_order_in_flight_and_stays_closed_without_one() {
    let mut lifetime = Lifetime::default();
    let now = Instant::now();
    assert_eq!(lifetime.want(0, now, TAIL), Want::Closed);
    assert_eq!(lifetime.want(1, now, TAIL), Want::Open);
    assert_eq!(
        lifetime.want(2, now + TAIL * 10, TAIL),
        Want::Open,
        "no tail runs while orders work"
    );
}

#[test]
fn the_tail_starts_when_the_last_order_ends_and_closes_only_when_it_expires() {
    let mut lifetime = Lifetime::default();
    let start = Instant::now();
    lifetime.want(1, start, TAIL);

    assert_eq!(lifetime.want(0, start, TAIL), Want::Tail(TAIL));
    assert_eq!(
        lifetime.want(0, start + TAIL / 2, TAIL),
        Want::Tail(TAIL - TAIL / 2)
    );
    assert_eq!(lifetime.want(0, start + TAIL, TAIL), Want::Close);
    assert_eq!(lifetime.want(0, start + TAIL * 2, TAIL), Want::Closed);
}

#[test]
fn a_relevant_update_during_the_tail_restarts_it() {
    let mut lifetime = Lifetime::default();
    let start = Instant::now();
    lifetime.want(1, start, TAIL);
    lifetime.want(0, start, TAIL);

    lifetime.heard(start + TAIL / 2);
    assert_eq!(
        lifetime.want(0, start + TAIL, TAIL),
        Want::Tail(TAIL / 2),
        "the late update pushed the close out"
    );
    assert_eq!(lifetime.want(0, start + TAIL / 2 + TAIL, TAIL), Want::Close);
}

#[test]
fn another_box_in_flight_during_the_tail_keeps_the_same_socket() {
    let mut lifetime = Lifetime::default();
    let start = Instant::now();
    lifetime.want(1, start, TAIL);
    lifetime.want(0, start, TAIL);
    assert_eq!(lifetime.want(3, start + TAIL / 2, TAIL), Want::Open);
    assert_eq!(
        lifetime.want(0, start + TAIL, TAIL),
        Want::Tail(TAIL),
        "the tail restarts from when the second box ended"
    );
}

#[test]
fn the_dhan_login_names_the_account_and_the_unverified_endpoint() {
    let endpoint = Endpoint::dhan("1000000003", "test-token");
    assert_eq!(endpoint.url, ORDER_STREAM_URL_UNVERIFIED);
    let login: serde_json::Value = serde_json::from_str(&endpoint.login).expect("json");
    assert_eq!(login["LoginReq"]["MsgCode"], 42);
    assert_eq!(login["LoginReq"]["ClientId"], "1000000003");
    assert_eq!(login["LoginReq"]["Token"], "test-token");
    assert_eq!(login["UserType"], "SELF");
}

fn exposure(in_flight: usize, matched: u64) -> Arc<Exposure> {
    Arc::new(Exposure {
        orders_in_flight: in_flight,
        matched_updates: matched,
        ..Exposure::default()
    })
}

struct Unbudgeted;

impl crate::dhan::socket_admission::Admits for Unbudgeted {
    fn admit(
        &self,
    ) -> std::pin::Pin<
        Box<dyn std::future::Future<Output = crate::server::state::GivingWay> + Send + '_>,
    > {
        Box::pin(async {
            crate::server::state::EngineState::new().gives_way_for(Socket::OrderUpdate)
        })
    }
}

const ALERT: &str = r#"{"Type":"order_alert","Data":{"OrderNo":"112111182198","CorrelationId":"2026-09-23-000001-e0","Status":"Traded","Quantity":75,"TradedQty":75,"AvgTradedPrice":351.05}}"#;

#[tokio::test]
async fn a_local_server_sees_the_login_the_update_reaches_the_executioner_and_the_tail_closes_it() {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
    let url = format!("ws://{}", listener.local_addr().expect("an address"));
    let (published, watched) = watch::channel(exposure(1, 0));
    let (forwarded, mut received) = mpsc::unbounded_channel();
    let endpoint = Endpoint {
        url,
        login: r#"{"LoginReq":{"MsgCode":42}}"#.to_owned(),
    };
    let (_tail, tail) = watch::channel(TAIL);
    let client = tokio::spawn(run(
        endpoint,
        tail,
        watched,
        std::sync::Arc::new(Unbudgeted),
        move |_: &str, update: Option<OrderUpdate>| {
            if let Some(update) = update {
                drop(forwarded.send(update));
            }
        },
        |detail| panic!("the stream reported {detail}"),
        |_| {},
    ));

    let (tcp, _) = listener.accept().await.expect("the stream connects");
    let mut server = accept_async(tcp).await.expect("the handshake completes");
    let login = server.next().await.expect("a message").expect("readable");
    assert_eq!(
        login,
        Message::Text(r#"{"LoginReq":{"MsgCode":42}}"#.into())
    );
    server
        .send(Message::Text(ALERT.into()))
        .await
        .expect("the alert is sent");

    let update = received.recv().await.expect("the update is forwarded");
    assert_eq!(update.order_id, "112111182198");
    assert_eq!(update.filled_units, Some(75));
    assert_eq!(update.average_price_units, Some(35_105_000));

    let ended_at = Instant::now();
    published.send_replace(exposure(0, 1));
    let closing = tokio::time::timeout(Duration::from_secs(5), server.next())
        .await
        .expect("the tail closes the socket");
    assert!(
        matches!(closing, Some(Ok(Message::Close(_))) | None),
        "{closing:?}"
    );
    assert!(
        ended_at.elapsed() >= TAIL - Duration::from_millis(20),
        "the socket closed before its tail ran out"
    );

    let idle = tokio::time::timeout(TAIL * 3, listener.accept()).await;
    assert!(idle.is_err(), "nothing in flight, so nothing reconnects");

    published.send_replace(exposure(1, 1));
    let reopened = tokio::time::timeout(Duration::from_secs(5), listener.accept()).await;
    assert!(reopened.is_ok(), "the next order in flight opens it again");
    client.abort();
}

#[test]
fn the_socket_is_wanted_for_the_whole_time_live_trading_is_on() {
    let exposure = |mode, orders_in_flight| crate::box_arbitrage::execution::orders::Exposure {
        mode,
        orders_in_flight,
        ..crate::box_arbitrage::execution::orders::Exposure::default()
    };
    assert_eq!(
        wanted(&exposure(
            crate::box_arbitrage::execution::records::Mode::Paper,
            0
        )),
        0
    );
    assert!(
        wanted(&exposure(
            crate::box_arbitrage::execution::records::Mode::Live,
            0
        )) > 0,
        "the socket must be up before the first live leg is sent, or its first fills are lost"
    );
    assert!(
        wanted(&exposure(
            crate::box_arbitrage::execution::records::Mode::Paper,
            2
        )) > 0
    );
}
