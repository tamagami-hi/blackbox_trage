use std::time::{Duration, Instant};

use futures_util::StreamExt;
use tokio::net::TcpListener;
use tokio_tungstenite::accept_async;
use tokio_tungstenite::tungstenite::Message;

use super::*;
use crate::box_arbitrage::execution::records::Mode;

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
        endpoint: Endpoint {
            url: url.to_owned(),
            login: format!(r#"{{"LoginReq":{{"MsgCode":42,"Token":"{token}"}}}}"#),
        },
        tail: TAIL,
        exposure,
    }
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
    let task = tokio::spawn(run(engine.clone(), engine.order_update_sessions()));

    engine.publish_order_update_session(Some(session(&url, "token-one", exposure.clone())));
    let (tcp, _) = listener.accept().await.expect("the stream connects");
    let mut first = accept_async(tcp).await.expect("the handshake completes");
    assert!(
        login_of(&mut first).await.contains("token-one"),
        "the socket logs in with the session the cycle published"
    );
    assert_eq!(
        engine.snapshot().feed.sockets.rows[4].standing,
        "open",
        "live trading is on, so the order update socket is up before the first live leg"
    );

    engine.publish_order_update_session(Some(session(&url, "token-one", exposure.clone())));
    engine.publish_order_update_session(Some(session(&url, "token-one", exposure.clone())));
    let again = tokio::time::timeout(TAIL * 3, listener.accept()).await;
    assert!(
        again.is_err(),
        "a profile apply and a main-feed reconnect both republish the same session, and neither \
         may close the order update socket"
    );
    assert_eq!(engine.snapshot().feed.sockets.rows[4].standing, "open");

    engine.publish_order_update_session(Some(session(&url, "token-two", exposure.clone())));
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
async fn live_off_with_nothing_in_flight_closes_the_socket_after_the_tail() {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
    let url = format!("ws://{}", listener.local_addr().expect("an address"));
    let engine = EngineState::new();
    let (published, exposure) = watch::channel(holding(Mode::Live, 0));
    let task = tokio::spawn(run(engine.clone(), engine.order_update_sessions()));

    engine.publish_order_update_session(Some(session(&url, "token-one", exposure)));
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
