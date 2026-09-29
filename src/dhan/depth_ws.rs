use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use tokio::sync::{mpsc, watch};
use tokio::task::JoinSet;
use tokio_tungstenite::{connect_async, tungstenite::Message};

use super::depth_packets::{DeepFrame, decode_deep_frame, subscribe_request, unsubscribe_request};
use super::depth_slots::{MAX_DEPTH_CONNECTIONS, Slots, changes, open_legs, plan_slots};
use super::instruments::subscription::Subscription;
use super::sockets::{Admission, Socket};
use crate::box_arbitrage::execution::orders::Exposure;
use crate::server::state::EngineState;

pub(crate) const TOO_MANY_CONNECTIONS: i16 = 805;
const RETRY_AFTER: [Duration; 4] = [
    Duration::from_secs(2),
    Duration::from_secs(5),
    Duration::from_secs(15),
    Duration::from_secs(30),
];

#[derive(Debug)]
pub(crate) enum DeepEvent {
    Frame(DeepFrame),
    Live {
        slot: usize,
        instruments: BTreeSet<Subscription>,
    },
}

enum Ended {
    Emptied,
    Closed(String),
    Refused(i16),
    Failed(String),
    Gone,
}

pub(crate) struct DepthPool {
    pub(crate) url: String,
    pub(crate) exposure: watch::Receiver<Arc<Exposure>>,
    pub(crate) watchlist: watch::Receiver<Arc<Vec<Subscription>>>,
    pub(crate) sockets_in_force: watch::Sender<usize>,
    pub(crate) events: mpsc::Sender<DeepEvent>,
    pub(crate) state: EngineState,
}

pub(crate) async fn run(pool: DepthPool) {
    let DepthPool {
        url,
        mut exposure,
        mut watchlist,
        sockets_in_force,
        events,
        state,
    } = pool;
    let mut links = JoinSet::new();
    let (shed_tx, mut shed_rx) = mpsc::channel::<i16>(MAX_DEPTH_CONNECTIONS);
    let mut senders = Vec::with_capacity(MAX_DEPTH_CONNECTIONS);
    for slot in 0..MAX_DEPTH_CONNECTIONS {
        let (sender, desired) = watch::channel(BTreeSet::new());
        senders.push(sender);
        links.spawn(link(Link {
            slot,
            url: url.clone(),
            desired,
            events: events.clone(),
            shed: shed_tx.clone(),
            state: state.clone(),
        }));
    }

    let mut slots: Slots = Vec::new();
    loop {
        let limit = state.depth_limit();
        let mut wanted = open_legs(&exposure.borrow_and_update());
        wanted.extend(watchlist.borrow_and_update().iter().cloned());
        slots = plan_slots(&slots, &wanted, limit);
        for (at, sender) in senders.iter().enumerate() {
            let next = slots.get(at).cloned().unwrap_or_default();
            sender.send_if_modified(|current| {
                if *current == next {
                    return false;
                }
                *current = next;
                true
            });
        }
        state.depth_planned(wanted.len(), &slots, limit);
        sockets_in_force.send_if_modified(|current| {
            let next = limit.min(MAX_DEPTH_CONNECTIONS);
            if *current == next {
                return false;
            }
            *current = next;
            true
        });
        tokio::select! {
            changed = exposure.changed() => {
                if changed.is_err() {
                    return;
                }
            }
            changed = watchlist.changed() => {
                if changed.is_err() {
                    return;
                }
            }
            Some(code) = shed_rx.recv() => state.depth_shed(code),
        }
    }
}

struct Link {
    slot: usize,
    url: String,
    desired: watch::Receiver<BTreeSet<Subscription>>,
    events: mpsc::Sender<DeepEvent>,
    shed: mpsc::Sender<i16>,
    state: EngineState,
}

async fn link(mut link: Link) {
    let socket = Socket::Depth(link.slot);
    let _closing = link.state.socket_closes_on_drop(socket);
    let mut failures = 0usize;
    loop {
        while link.desired.borrow_and_update().is_empty() {
            if link.desired.changed().await.is_err() {
                return;
            }
        }
        hold_for_the_budget(&link.state, socket).await;
        let ended = session(&mut link).await;
        let lost = DeepEvent::Live {
            slot: link.slot,
            instruments: BTreeSet::new(),
        };
        if link.events.send(lost).await.is_err() {
            return;
        }
        match ended {
            Ended::Emptied => {
                link.state.socket_closed_cleanly(socket);
                failures = 0;
                continue;
            }
            Ended::Gone => {
                link.state.socket_closed_cleanly(socket);
                return;
            }
            Ended::Closed(detail) => {
                link.state.socket_closed_cleanly(socket);
                link.state.depth_lost(link.slot, detail);
            }
            Ended::Refused(code) => {
                link.state.socket_disconnected_by_dhan(socket, code);
                link.state.depth_lost(
                    link.slot,
                    format!("Dhan disconnected the depth socket with code {code}"),
                );
                if code == TOO_MANY_CONNECTIONS && link.shed.send(code).await.is_err() {
                    return;
                }
            }
            Ended::Failed(detail) => {
                link.state.socket_held(socket, &detail);
                link.state.depth_lost(link.slot, detail);
            }
        }
        let wait = RETRY_AFTER[failures.min(RETRY_AFTER.len() - 1)];
        failures += 1;
        tokio::time::sleep(wait).await;
    }
}

async fn session(link: &mut Link) -> Ended {
    let mut socket = match connect_async(&link.url).await {
        Ok((socket, _)) => socket,
        Err(error) => {
            return Ended::Failed(format!("the depth socket would not open: {error}"));
        }
    };
    link.state.depth_connected(link.slot);
    link.state.socket_opened(Socket::Depth(link.slot));
    let mut live: BTreeSet<Subscription> = BTreeSet::new();

    loop {
        let next = link.desired.borrow_and_update().clone();
        if next.is_empty() {
            drop(socket.close(None).await);
            return Ended::Emptied;
        }
        if next != live {
            let (added, removed) = changes(&live, &next);
            for request in [
                (!removed.is_empty()).then(|| unsubscribe_request(&removed)),
                (!added.is_empty()).then(|| subscribe_request(&added)),
            ]
            .into_iter()
            .flatten()
            {
                if let Err(error) = socket.send(Message::Text(request.into())).await {
                    return Ended::Failed(format!(
                        "a depth subscription could not be sent: {error}"
                    ));
                }
            }
            live = next;
            let event = DeepEvent::Live {
                slot: link.slot,
                instruments: live.clone(),
            };
            if link.events.send(event).await.is_err() {
                return Ended::Gone;
            }
        }

        tokio::select! {
            changed = link.desired.changed() => {
                if changed.is_err() {
                    drop(socket.close(None).await);
                    return Ended::Gone;
                }
            }
            message = socket.next() => match message {
                None => return Ended::Failed("the depth socket ended".to_owned()),
                Some(Err(error)) => return Ended::Failed(format!("the depth socket failed: {error}")),
                Some(Ok(Message::Binary(data))) => {
                    let frame = decode_deep_frame(&data);
                    link.state.depth_frame(data.len());
                    if let Some(code) = frame.disconnect {
                        return Ended::Refused(code);
                    }
                    if link.events.send(DeepEvent::Frame(frame)).await.is_err() {
                        return Ended::Gone;
                    }
                }
                Some(Ok(Message::Ping(data))) => {
                    if let Err(error) = socket.send(Message::Pong(data)).await {
                        return Ended::Failed(format!("a depth pong could not be sent: {error}"));
                    }
                }
                Some(Ok(Message::Close(frame))) => {
                    return Ended::Closed(format!("Dhan closed the depth socket: {frame:?}"));
                }
                Some(Ok(Message::Text(text))) => link.state.depth_text(&text),
                Some(Ok(Message::Pong(_) | Message::Frame(_))) => {}
            },
        }
    }
}

async fn hold_for_the_budget(state: &EngineState, socket: Socket) {
    loop {
        let Admission::Wait { until_ms } = state.socket_admits(socket) else {
            return;
        };
        let left = until_ms.saturating_sub(crate::server::state::now_millis());
        if left <= 0 {
            return;
        }
        state.socket_waited(socket, until_ms);
        tokio::time::sleep(Duration::from_millis(left as u64)).await;
    }
}
