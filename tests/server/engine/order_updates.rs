use std::sync::Arc;
use std::time::{Duration, Instant};

use futures_util::StreamExt;
use tokio::net::TcpListener;
use tokio::sync::watch;
use tokio_tungstenite::accept_async;
use tokio_tungstenite::tungstenite::Message;

use super::*;
use crate::box_arbitrage::execution::orders::Exposure;
use crate::box_arbitrage::execution::records::Mode;
use crate::dhan::order_stream::Endpoint;

const TAIL: Duration = Duration::from_millis(150);

fn holding(mode: Mode, in_flight: usize) -> Arc<Exposure> {
    Arc::new(Exposure {
        mode,
        orders_in_flight: in_flight,
        ..Exposure::default()
    })
}

fn session(url: &str, token: &str, exposure: watch::Receiver<Arc<Exposure>>) -> Session {
    Session {
        order_endpoint: Endpoint {
            url: url.to_owned(),
            login: format!(r#"{{"LoginReq":{{"MsgCode":42,"Token":"{token}"}}}}"#),
        },
        depth_url: format!("{url}/depth?token={token}"),
        exposure,
    }
}

#[tokio::test]
async fn an_unconfigured_tail_keeps_the_socket_while_live_and_closes_it_the_moment_live_ends() {
    let engine = EngineState::new();
    engine.refresh_order_stream_tail().await;
    assert_eq!(
        *engine.order_stream_tail().borrow(),
        Duration::ZERO,
        "no profile sets a tail, so there is no tail to honour, not no socket"
    );
    let mut lifetime = crate::dhan::order_stream::Lifetime::default();
    let now = Instant::now();
    assert_eq!(
        lifetime.want(1, now, Duration::ZERO),
        crate::dhan::order_stream::Want::Open,
        "the engine still hears a live order's fills without a configured tail"
    );
    assert_eq!(
        lifetime.want(0, now, Duration::ZERO),
        crate::dhan::order_stream::Want::Close,
        "with no tail the socket closes the moment neither live nor a live order holds it"
    );
}

async fn login_of(
    server: &mut tokio_tungstenite::WebSocketStream<tokio::net::TcpStream>,
) -> String {
    match server.next().await.expect("a message").expect("readable") {
        Message::Text(text) => text.to_string(),
        other => panic!("the login was not text: {other:?}"),
    }
}

#[tokio::test]
async fn a_profile_apply_and_a_feed_reconnect_leave_the_socket_open_and_a_new_session_reopens_it() {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
    let url = format!("ws://{}", listener.local_addr().expect("an address"));
    let engine = EngineState::new();
    let (_published, exposure) = watch::channel(holding(Mode::Live, 0));
    let task = tokio::spawn(run(engine.clone(), engine.sessions()));

    engine.publish_session(Some(session(&url, "token-one", exposure.clone())));
    let (tcp, _) = listener.accept().await.expect("the stream connects");
    let mut first = accept_async(tcp).await.expect("the handshake completes");
    assert!(
        login_of(&mut first).await.contains("token-one"),
        "the socket logs in with the session the cycle published"
    );
    assert_eq!(
        engine.snapshot().feed.sockets.rows[crate::dhan::depth_slots::MAX_DEPTH_CONNECTIONS + 1]
            .standing,
        "open",
        "live trading is on, so the order update socket is up before the first live leg"
    );

    engine.publish_session(Some(session(&url, "token-one", exposure.clone())));
    engine.publish_session(Some(session(&url, "token-one", exposure.clone())));
    let again = tokio::time::timeout(TAIL * 3, listener.accept()).await;
    assert!(
        again.is_err(),
        "a profile apply and a main-feed reconnect both republish the same session, and neither \
         may close the order update socket"
    );
    assert_eq!(
        engine.snapshot().feed.sockets.rows[crate::dhan::depth_slots::MAX_DEPTH_CONNECTIONS + 1]
            .standing,
        "open"
    );

    engine.publish_session(Some(session(&url, "token-two", exposure.clone())));
    let (tcp, _) = tokio::time::timeout(Duration::from_secs(5), listener.accept())
        .await
        .expect("a new session reconnects")
        .expect("the stream connects");
    let mut second = accept_async(tcp).await.expect("the handshake completes");
    assert!(
        login_of(&mut second).await.contains("token-two"),
        "the daily login changes the token, so the socket must carry the new one"
    );
    let ended = first.next().await;
    assert!(
        matches!(ended, None | Some(Err(_)) | Some(Ok(Message::Close(_)))),
        "the socket on the retired token is let go: {ended:?}"
    );
    task.abort();
}

#[tokio::test]
async fn a_closed_exposure_channel_does_not_end_the_socket_for_the_rest_of_the_engines_life() {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
    let url = format!("ws://{}", listener.local_addr().expect("an address"));
    let engine = EngineState::new();
    let yesterday = watch::channel(holding(Mode::Live, 0));
    let task = tokio::spawn(run(engine.clone(), engine.sessions()));

    engine.publish_session(Some(session(&url, "token-one", yesterday.1.clone())));
    let (tcp, _) = listener.accept().await.expect("the stream connects");
    let mut first = accept_async(tcp).await.expect("the handshake completes");
    drop(login_of(&mut first).await);

    drop(yesterday);
    let spinning = tokio::time::timeout(TAIL * 4, listener.accept()).await;
    assert!(
        spinning.is_err(),
        "the day's executioner ended, so the stale session's exposure channel is closed: the \
         task must wait for the next session rather than spin on the dead one"
    );

    let (_today, exposure) = watch::channel(holding(Mode::Live, 0));
    engine.publish_session(Some(session(&url, "token-two", exposure)));
    let (tcp, _) = tokio::time::timeout(Duration::from_secs(5), listener.accept())
        .await
        .expect("tomorrow's session reconnects the socket")
        .expect("the stream connects");
    let mut second = accept_async(tcp).await.expect("the handshake completes");
    assert!(
        login_of(&mut second).await.contains("token-two"),
        "the second trading day's socket carries that day's token"
    );
    task.abort();
}

#[tokio::test]
async fn live_off_with_nothing_in_flight_closes_the_socket_after_the_tail() {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
    let url = format!("ws://{}", listener.local_addr().expect("an address"));
    let engine = EngineState::new();
    engine.set_order_stream_tail(TAIL);
    let (published, exposure) = watch::channel(holding(Mode::Live, 0));
    let task = tokio::spawn(run(engine.clone(), engine.sessions()));

    engine.publish_session(Some(session(&url, "token-one", exposure)));
    let (tcp, _) = listener.accept().await.expect("the stream connects");
    let mut server = accept_async(tcp).await.expect("the handshake completes");
    drop(login_of(&mut server).await);

    let switched_at = Instant::now();
    published.send_replace(holding(Mode::Paper, 0));
    let closing = tokio::time::timeout(Duration::from_secs(5), server.next())
        .await
        .expect("the tail closes the socket");
    assert!(
        matches!(closing, Some(Ok(Message::Close(_))) | None),
        "{closing:?}"
    );
    assert!(
        switched_at.elapsed() >= TAIL - Duration::from_millis(20),
        "the socket closed before its tail ran out"
    );
    let idle = tokio::time::timeout(TAIL * 3, listener.accept()).await;
    assert!(
        idle.is_err(),
        "live is off and nothing is in flight, so nothing reconnects"
    );
    task.abort();
}

#[tokio::test]
async fn a_profile_apply_that_changes_only_the_tail_leaves_the_socket_open() {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
    let url = format!("ws://{}", listener.local_addr().expect("an address"));
    let engine = EngineState::new();
    engine.set_order_stream_tail(TAIL);
    let (_published, exposure) = watch::channel(holding(Mode::Live, 0));
    let task = tokio::spawn(run(engine.clone(), engine.sessions()));

    engine.publish_session(Some(session(&url, "token-one", exposure)));
    let (tcp, _) = listener.accept().await.expect("the stream connects");
    let mut server = accept_async(tcp).await.expect("the handshake completes");
    drop(login_of(&mut server).await);

    engine.set_order_stream_tail(TAIL * 4);
    let again = tokio::time::timeout(TAIL * 3, listener.accept()).await;
    assert!(
        again.is_err(),
        "the tail is not part of the session, so changing it must not make a deaf window while a \
         live order could be filling"
    );
    assert_eq!(
        engine.snapshot().feed.sockets.rows[crate::dhan::depth_slots::MAX_DEPTH_CONNECTIONS + 1]
            .standing,
        "open"
    );
    task.abort();
}
