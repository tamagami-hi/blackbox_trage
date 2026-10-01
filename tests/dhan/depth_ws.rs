use std::time::Duration;

use futures_util::StreamExt;
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinHandle;
use tokio_tungstenite::{WebSocketStream, accept_async};

use super::*;
use crate::dhan::instruments::segments::ExchangeSegment;

const LATER: Duration = Duration::from_millis(300);

#[tokio::test]
async fn switching_the_depth_feed_off_closes_both_warm_sockets_and_clears_its_capacity() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let state = EngineState::new();
    let (_exposing, exposure) = watch::channel(Arc::new(Exposure::default()));
    let (_watching, watchlist) = watch::channel(Arc::new(Watched::default()));
    let (enabled, changes) = watch::channel(true);
    let capacity = Arc::new(watch::Sender::new(Capacity::default()));
    let live = Arc::new(watch::Sender::new(LiveSlots::default()));
    let task = tokio::spawn(run(DepthPool {
        url: format!("ws://{}", listener.local_addr().unwrap()),
        exposure,
        watchlist,
        capacity: Arc::clone(&capacity),
        live: Arc::clone(&live),
        waiting: Arc::new(Waiting::default()),
        state,
        enabled: changes,
    }));
    let mut first = opened(&listener).await;
    let mut second = opened(&listener).await;
    enabled.send_replace(false);
    for socket in [&mut first, &mut second] {
        let closed = tokio::time::timeout(Duration::from_secs(2), socket.next())
            .await
            .unwrap();
        assert!(
            matches!(closed, Some(Ok(Message::Close(_))) | None),
            "{closed:?}"
        );
    }
    let no_reconnect = tokio::time::timeout(Duration::from_millis(100), listener.accept()).await;
    assert!(no_reconnect.is_err(), "disabled sockets stay closed");
    assert_eq!(capacity.borrow().ceiling, 0);
    assert_eq!(capacity.borrow().open, 0);
    assert!(live.borrow().iter().all(BTreeSet::is_empty));
    task.abort();
}

fn contract(id: u32) -> Subscription {
    Subscription {
        segment: ExchangeSegment::NseFno,
        security_id: id.to_string(),
    }
}

fn carrying(ids: &[u32]) -> SlotWant {
    SlotWant {
        open: true,
        instruments: ids.iter().map(|id| contract(*id)).collect(),
    }
}

fn started(url: String, want: watch::Receiver<SlotWant>, waiting: Arc<Waiting>) -> JoinHandle<()> {
    let (reports, mut reported) = mpsc::channel(MAX_DEPTH_CONNECTIONS * 4);
    tokio::spawn(async move { while reported.recv().await.is_some() {} });
    tokio::spawn(link(Link {
        slot: 0,
        url,
        want,
        waiting,
        reports,
        state: EngineState::new(),
    }))
}

async fn opened(listener: &TcpListener) -> WebSocketStream<TcpStream> {
    let (tcp, _) = listener.accept().await.expect("the depth socket connects");
    accept_async(tcp).await.expect("the handshake completes")
}

async fn subscribe_read(server: &mut WebSocketStream<TcpStream>) -> String {
    match server.next().await {
        Some(Ok(Message::Text(text))) => text.to_string(),
        other => panic!("a subscribe was expected, not {other:?}"),
    }
}

#[tokio::test]
async fn each_contract_is_stamped_when_its_own_subscribe_goes_out() {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
    let url = format!("ws://{}", listener.local_addr().expect("an address"));
    let (wanting, want) = watch::channel(carrying(&[51_382]));
    let waiting = Arc::new(Waiting::default());
    let client = started(url, want, Arc::clone(&waiting));
    let mut server = opened(&listener).await;
    assert!(subscribe_read(&mut server).await.contains("51382"));

    tokio::time::sleep(LATER).await;
    wanting.send_replace(carrying(&[51_382, 51_383]));
    let added = subscribe_read(&mut server).await;
    assert!(
        added.contains("51383") && !added.contains("51382"),
        "{added}"
    );
    tokio::time::sleep(Duration::from_millis(50)).await;

    let stamped = waiting.take().subscribed;
    let first = stamped[&(ExchangeSegment::NseFno, 51_382)];
    let later = stamped[&(ExchangeSegment::NseFno, 51_383)];
    assert!(
        later.saturating_duration_since(first) >= LATER,
        "the contract added to the open socket waits from its own subscribe; the one already on \
         it keeps the time it was asked for"
    );
    client.abort();
}

#[tokio::test(start_paused = true)]
async fn a_silent_socket_carrying_contracts_is_left_open_and_never_reconnected() {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
    let url = format!("ws://{}", listener.local_addr().expect("an address"));
    let (_wanting, want) = watch::channel(carrying(&[51_382]));
    let client = started(url, want, Arc::new(Waiting::default()));
    let mut server = opened(&listener).await;
    assert!(subscribe_read(&mut server).await.contains("51382"));

    let silence = tokio::time::timeout(Duration::from_secs(120), server.next()).await;
    assert!(
        silence.is_err(),
        "an illiquid book can stay still for minutes, so two minutes of silence must not close \
         the socket: {silence:?}"
    );
    let again = tokio::time::timeout(Duration::from_secs(1), listener.accept()).await;
    assert!(again.is_err(), "nothing reconnects a quiet socket");
    client.abort();
}
