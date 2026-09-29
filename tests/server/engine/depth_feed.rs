use std::sync::Arc;
use std::time::Duration;

use futures_util::StreamExt;
use tokio::net::TcpListener;
use tokio::sync::watch;
use tokio_tungstenite::accept_async;
use tokio_tungstenite::tungstenite::Message;

use super::*;
use crate::box_arbitrage::execution::orders::Exposure;
use crate::dhan::instruments::segments::ExchangeSegment;
use crate::server::engine::session::Session;

const PATIENCE: Duration = Duration::from_millis(400);

fn watched() -> Arc<Vec<Subscription>> {
    Arc::new(vec![Subscription {
        segment: ExchangeSegment::NseFno,
        security_id: "43492".to_owned(),
    }])
}

fn session(
    url: &str,
    token: &str,
    tail: Duration,
    exposure: watch::Receiver<Arc<Exposure>>,
) -> Session {
    Session {
        order_endpoint: crate::dhan::order_stream::Endpoint {
            url: format!("{url}/orders"),
            login: r#"{"LoginReq":{"MsgCode":42}}"#.to_owned(),
        },
        depth_url: format!("{url}/depth?token={token}"),
        order_stream_tail: tail,
        exposure,
    }
}

#[tokio::test]
async fn the_depth_sockets_outlive_the_main_feeds_connection_and_follow_only_a_new_session() {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
    let url = format!("ws://{}", listener.local_addr().expect("an address"));
    let engine = EngineState::new();
    let (_exposing, exposure) = watch::channel(Arc::new(Exposure::default()));
    let (_watching, watchlist) = watch::channel(watched());
    let sockets_in_force = Arc::new(watch::Sender::new(0));
    let live = Arc::new(watch::Sender::new(LiveSlots::default()));
    let mut live_seen = live.subscribe();
    let waiting = Arc::new(crate::dhan::depth_waiting::Waiting::default());
    let task = tokio::spawn(run(
        engine.clone(),
        engine.sessions(),
        Channels {
            watchlist,
            sockets_in_force,
            live: Arc::clone(&live),
            waiting: Arc::clone(&waiting),
        },
    ));

    engine.publish_session(Some(session(
        &url,
        "token-one",
        Duration::from_millis(150),
        exposure.clone(),
    )));
    let (tcp, _) = listener.accept().await.expect("a depth socket connects");
    let mut first = accept_async(tcp).await.expect("the handshake completes");
    let subscribed = first.next().await.expect("a message").expect("readable");
    assert!(
        matches!(&subscribed, Message::Text(text) if text.contains("43492")),
        "the socket subscribes what the watchlist wants: {subscribed:?}"
    );
    live_seen.changed().await.expect("the live slots publish");
    assert_eq!(
        engine.snapshot().feed.sockets.rows[1].standing,
        "open",
        "the pool now runs above the main feed's connection"
    );

    engine.publish_session(Some(session(
        &url,
        "token-one",
        Duration::from_millis(150),
        exposure.clone(),
    )));
    engine.publish_session(Some(session(
        &url,
        "token-one",
        Duration::from_millis(9_000),
        exposure.clone(),
    )));
    let again = tokio::time::timeout(PATIENCE, listener.accept()).await;
    assert!(
        again.is_err(),
        "a main-feed reconnect republishes the same session, and a changed order stream tail is \
         none of the depth pool's business: an open box keeps its 20-level book through both"
    );
    assert_eq!(engine.snapshot().feed.sockets.rows[1].standing, "open");

    engine.publish_session(Some(session(
        &url,
        "token-two",
        Duration::from_millis(150),
        exposure,
    )));
    let reopened = tokio::time::timeout(Duration::from_secs(5), listener.accept()).await;
    assert!(
        reopened.is_ok(),
        "a new day's token is a new socket, since the token is in the URL"
    );
    task.abort();
}
