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

async fn until_open(engine: &EngineState, row: usize) {
    for _ in 0..200 {
        if engine.snapshot().feed.sockets.rows[row].standing == "open" {
            return;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    panic!(
        "socket row {row} never opened: {:?}",
        engine.snapshot().feed.sockets.rows[row]
    );
}

fn watched() -> Arc<Watched> {
    Arc::new(Watched {
        ranked: vec![crate::dhan::depth_slots::Want {
            instrument: crate::dhan::instruments::subscription::Subscription {
                segment: ExchangeSegment::NseFno,
                security_id: "43492".to_owned(),
            },
            tier: crate::dhan::depth_slots::Tier::Qualifying,
        }],
        beyond_the_cap: 0,
    })
}

fn session(url: &str, token: &str, exposure: watch::Receiver<Arc<Exposure>>) -> Session {
    Session {
        order_endpoint: crate::dhan::order_stream::Endpoint {
            url: format!("{url}/orders"),
            login: r#"{"LoginReq":{"MsgCode":42}}"#.to_owned(),
        },
        depth_url: format!("{url}/depth?token={token}"),
        exposure,
    }
}

#[tokio::test]
async fn dhans_close_frame_on_a_depth_socket_frees_its_slot_at_once_and_it_reopens() {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
    let url = format!("ws://{}", listener.local_addr().expect("an address"));
    let engine = EngineState::new();
    let (_exposing, exposure) = watch::channel(Arc::new(Exposure::default()));
    let (_watching, watchlist) = watch::channel(watched());
    let capacity = Arc::new(watch::Sender::new(
        crate::dhan::depth_slots::Capacity::default(),
    ));
    let live = Arc::new(watch::Sender::new(LiveSlots::default()));
    let waiting = Arc::new(crate::dhan::depth_waiting::Waiting::default());
    let task = tokio::spawn(run(
        engine.clone(),
        engine.sessions(),
        Channels {
            watchlist,
            capacity,
            live: Arc::clone(&live),
            waiting,
        },
    ));

    engine.publish_session(Some(session(&url, "token-one", exposure)));
    let (first, _) = listener.accept().await.expect("the base socket connects");
    let mut one = accept_async(first).await.expect("the handshake completes");
    let (second, _) = tokio::time::timeout(Duration::from_secs(5), listener.accept())
        .await
        .expect("the warm pair opens")
        .expect("the stream connects");
    let two = accept_async(second).await.expect("the handshake completes");
    until_open(&engine, 1).await;
    until_open(&engine, 2).await;

    let spoke = tokio::time::timeout(PATIENCE, one.next()).await;
    let (mut carrier, empty) = if spoke.is_ok() {
        (one, two)
    } else {
        (two, one)
    };
    drop(empty);

    futures_util::SinkExt::send(&mut carrier, Message::Close(None))
        .await
        .expect("Dhan closes the socket");
    for _ in 0..200 {
        if engine.snapshot().feed.sockets.rows[1].standing == "closed" {
            break;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }

    let row = &engine.snapshot().feed.sockets.rows[1];
    assert_eq!(row.standing, "closed");
    assert_eq!(
        row.held_ms_left, None,
        "a close frame either way means the socket is gone, so its slot is free at once rather \
         than counting for the 40 s window"
    );
    assert_eq!(row.counts, 0);
    task.abort();
}

#[tokio::test]
async fn a_depth_socket_asked_to_give_way_closes_and_its_slot_frees() {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
    let url = format!("ws://{}", listener.local_addr().expect("an address"));
    let engine = EngineState::new();
    let (_exposing, exposure) = watch::channel(Arc::new(Exposure::default()));
    let (_watching, watchlist) = watch::channel(watched());
    let capacity = Arc::new(watch::Sender::new(
        crate::dhan::depth_slots::Capacity::default(),
    ));
    let live = Arc::new(watch::Sender::new(LiveSlots::default()));
    let waiting = Arc::new(crate::dhan::depth_waiting::Waiting::default());
    let task = tokio::spawn(run(
        engine.clone(),
        engine.sessions(),
        Channels {
            watchlist,
            capacity,
            live: Arc::clone(&live),
            waiting,
        },
    ));

    engine.publish_session(Some(session(&url, "token-one", exposure)));
    let (first, _) = listener.accept().await.expect("the base socket connects");
    let mut one = accept_async(first).await.expect("the handshake completes");
    let (second, _) = tokio::time::timeout(Duration::from_secs(5), listener.accept())
        .await
        .expect("the warm pair opens")
        .expect("the stream connects");
    let two = accept_async(second).await.expect("the handshake completes");
    until_open(&engine, 1).await;
    until_open(&engine, 2).await;

    let spoke = tokio::time::timeout(PATIENCE, one.next()).await;
    let (mut carrier, mut empty) = if spoke.is_ok() {
        (one, two)
    } else {
        (two, one)
    };

    let mut giving_way = engine.gives_way_for(crate::dhan::sockets::Socket::MainFeed);
    giving_way.also(1);

    let closing = tokio::time::timeout(Duration::from_secs(5), empty.next())
        .await
        .expect("the socket asked to give way closes");
    assert!(
        matches!(closing, Some(Ok(Message::Close(_))) | None),
        "it closes cleanly, so Dhan frees the slot at once: {closing:?}"
    );
    assert!(
        tokio::time::timeout(PATIENCE, carrier.next())
            .await
            .is_err(),
        "only the socket asked for gives way; the other keeps streaming"
    );
    task.abort();
}

#[tokio::test]
async fn the_depth_sockets_outlive_the_main_feeds_connection_and_follow_only_a_new_session() {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
    let url = format!("ws://{}", listener.local_addr().expect("an address"));
    let engine = EngineState::new();
    let (_exposing, exposure) = watch::channel(Arc::new(Exposure::default()));
    let (_watching, watchlist) = watch::channel(watched());
    let capacity = Arc::new(watch::Sender::new(
        crate::dhan::depth_slots::Capacity::default(),
    ));
    let live = Arc::new(watch::Sender::new(LiveSlots::default()));
    let mut live_seen = live.subscribe();
    let waiting = Arc::new(crate::dhan::depth_waiting::Waiting::default());
    let task = tokio::spawn(run(
        engine.clone(),
        engine.sessions(),
        Channels {
            watchlist,
            capacity,
            live: Arc::clone(&live),
            waiting: Arc::clone(&waiting),
        },
    ));

    engine.publish_session(Some(session(&url, "token-one", exposure.clone())));
    let (tcp, _) = listener.accept().await.expect("a depth socket connects");
    let mut first = accept_async(tcp).await.expect("the handshake completes");
    let subscribed = first.next().await.expect("a message").expect("readable");
    assert!(
        matches!(&subscribed, Message::Text(text) if text.contains("43492")),
        "the socket subscribes what the watchlist wants: {subscribed:?}"
    );
    live_seen.changed().await.expect("the live slots publish");
    let (spare, _) = tokio::time::timeout(Duration::from_secs(5), listener.accept())
        .await
        .expect("the second base socket opens with the feed, warm")
        .expect("the stream connects");
    let mut second_base = accept_async(spare).await.expect("the handshake completes");
    until_open(&engine, 1).await;
    until_open(&engine, 2).await;

    engine.publish_session(Some(session(&url, "token-one", exposure.clone())));
    engine.publish_session(Some(session(&url, "token-one", exposure.clone())));
    let again = tokio::time::timeout(PATIENCE, listener.accept()).await;
    assert!(
        again.is_err(),
        "a main-feed reconnect republishes the same session, and an open box must keep its \
         20-level book through it"
    );
    assert_eq!(engine.snapshot().feed.sockets.rows[1].standing, "open");
    assert!(
        tokio::time::timeout(PATIENCE, second_base.next())
            .await
            .is_err(),
        "the warm base socket carrying nothing is not closed either"
    );

    engine.publish_session(Some(session(&url, "token-two", exposure)));
    let reopened = tokio::time::timeout(Duration::from_secs(5), listener.accept()).await;
    assert!(
        reopened.is_ok(),
        "a new day's token is a new socket, since the token is in the URL"
    );
    task.abort();
}
