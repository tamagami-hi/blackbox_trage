use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::{Duration, Instant};

use futures_util::{SinkExt, StreamExt};
use tokio::sync::{mpsc, watch};
use tokio::task::JoinSet;
use tokio_tungstenite::{connect_async, tungstenite::Message};

use super::depth_packets::{decode_deep_frame, subscribe_request, unsubscribe_request};
use super::depth_slots::{
    Capacity, MAX_DEPTH_CONNECTIONS, Slots, Want, changes, depth_ceiling, open_legs, plan_slots,
    sockets_wanted,
};
use super::depth_waiting::Waiting;
use super::instruments::subscription::Subscription;
use super::sockets::{Admission, Socket};
use crate::box_arbitrage::execution::orders::Exposure;
use crate::box_arbitrage::watcher::watchlist::Watched;
use crate::market::clock::elapsed_us;
use crate::server::state::depth_cells::DepthFrame;
use crate::server::state::{EngineState, now_millis};

pub(crate) const TOO_MANY_CONNECTIONS: i16 = 805;
const RETRY_AFTER: [Duration; 4] = [
    Duration::from_secs(2),
    Duration::from_secs(5),
    Duration::from_secs(15),
    Duration::from_secs(30),
];

pub(crate) type LiveSlots = Arc<Slots>;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct SlotWant {
    pub(crate) open: bool,
    pub(crate) instruments: BTreeSet<Subscription>,
}

enum Report {
    Opened(usize),
    Down(usize),
    Live {
        slot: usize,
        instruments: BTreeSet<Subscription>,
    },
    Refused(i16),
}

enum Ended {
    Released,
    Closed(String),
    Refused(i16),
    Failed(String),
    Gone,
}

pub(crate) struct DepthPool {
    pub(crate) url: String,
    pub(crate) exposure: watch::Receiver<Arc<Exposure>>,
    pub(crate) watchlist: watch::Receiver<Arc<Watched>>,
    pub(crate) capacity: Arc<watch::Sender<Capacity>>,
    pub(crate) live: Arc<watch::Sender<LiveSlots>>,
    pub(crate) waiting: Arc<Waiting>,
    pub(crate) state: EngineState,
    pub(crate) enabled: watch::Receiver<bool>,
}

pub(crate) async fn run(pool: DepthPool) {
    let DepthPool {
        url,
        mut exposure,
        mut watchlist,
        capacity,
        live,
        waiting,
        state,
        mut enabled,
    } = pool;
    let mut links = JoinSet::new();
    let (report_tx, mut reports) = mpsc::channel::<Report>(MAX_DEPTH_CONNECTIONS * 4);
    let mut senders = Vec::with_capacity(MAX_DEPTH_CONNECTIONS);
    for slot in 0..MAX_DEPTH_CONNECTIONS {
        let (sender, want) = watch::channel(SlotWant::default());
        senders.push(sender);
        links.spawn(link(Link {
            slot,
            url: url.clone(),
            want,
            waiting: Arc::clone(&waiting),
            reports: report_tx.clone(),
            state: state.clone(),
        }));
    }
    let _releasing = ReleasingLiveSlots {
        live: Arc::clone(&live),
    };

    let mut slots: Slots = Vec::new();
    let mut connected = [false; MAX_DEPTH_CONNECTIONS];
    loop {
        let held = exposure.borrow_and_update().clone();
        let watched = watchlist.borrow_and_update().clone();
        let is_enabled = *enabled.borrow_and_update();
        let ceiling = if is_enabled {
            depth_ceiling(
                super::order_stream::wanted(&held) > 0,
                state.depth_shed_count(),
            )
        } else {
            0
        };
        let mut wanted = if is_enabled {
            open_legs(&held)
        } else {
            Vec::new()
        };
        if is_enabled {
            wanted.extend(watched.ranked.iter().cloned());
        }
        let demand = if is_enabled {
            demanded(&wanted) + watched.beyond_the_cap
        } else {
            0
        };
        let sockets = if is_enabled {
            sockets_wanted(demand, &slots, ceiling)
        } else {
            0
        };
        let given_way = state.depth_giving_way();
        let mut available = connected;
        for slot in &given_way {
            if let Some(open) = available.get_mut(*slot) {
                *open = false;
            }
        }
        slots = plan_slots(&slots, &wanted, &available, sockets);
        for (at, sender) in senders.iter().enumerate() {
            let next = SlotWant {
                open: at < sockets && !given_way.contains(&at),
                instruments: slots.get(at).cloned().unwrap_or_default(),
            };
            sender.send_if_modified(|current| {
                if *current == next {
                    return false;
                }
                *current = next;
                true
            });
        }
        state.depth_planned(demand, &slots, ceiling);
        capacity.send_if_modified(|current| {
            let next = Capacity {
                ceiling,
                open: connected.iter().filter(|open| **open).count(),
            };
            if *current == next {
                return false;
            }
            *current = next;
            true
        });
        tokio::select! {
            changed = enabled.changed() => {
                if changed.is_err() {
                    return;
                }
            }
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
            () = state.wait_for_giving_way() => {}
            Some(report) = reports.recv() => match report {
                Report::Refused(code) => state.depth_shed(code),
                Report::Opened(slot) => {
                    if let Some(open) = connected.get_mut(slot) {
                        *open = true;
                    }
                }
                Report::Down(slot) => {
                    if let Some(open) = connected.get_mut(slot) {
                        *open = false;
                    }
                }
                Report::Live { slot, instruments } => {
                    live.send_if_modified(|current| {
                        let mut next = current.as_ref().clone();
                        if next.len() <= slot {
                            next.resize(slot + 1, BTreeSet::new());
                        }
                        if next[slot] == instruments {
                            return false;
                        }
                        next[slot] = instruments;
                        *current = Arc::new(next);
                        true
                    });
                }
            },
        }
    }
}

fn demanded(wanted: &[Want]) -> usize {
    let mut seen: BTreeSet<&Subscription> = BTreeSet::new();
    for want in wanted {
        seen.insert(&want.instrument);
    }
    seen.len()
}

struct ReleasingLiveSlots {
    live: Arc<watch::Sender<LiveSlots>>,
}

impl Drop for ReleasingLiveSlots {
    fn drop(&mut self) {
        self.live.send_if_modified(|current| {
            if current.iter().all(BTreeSet::is_empty) {
                return false;
            }
            *current = Arc::new(Vec::new());
            true
        });
    }
}

struct Link {
    slot: usize,
    url: String,
    want: watch::Receiver<SlotWant>,
    waiting: Arc<Waiting>,
    reports: mpsc::Sender<Report>,
    state: EngineState,
}

impl Link {
    async fn report(&self, report: Report) -> bool {
        self.reports.send(report).await.is_ok()
    }

    async fn publish(&self, instruments: BTreeSet<Subscription>) -> bool {
        self.report(Report::Live {
            slot: self.slot,
            instruments,
        })
        .await
    }
}

async fn link(mut link: Link) {
    let socket = Socket::Depth(link.slot);
    let _closing = link.state.socket_closes_on_drop(socket);
    let mut failures = 0usize;
    loop {
        while !link.want.borrow_and_update().open {
            link.state.depth_idle(link.slot);
            if link.want.changed().await.is_err() {
                return;
            }
        }
        hold_for_the_budget(&link.state, socket).await;
        if !link.want.borrow().open {
            continue;
        }
        let ended = session(&mut link).await;
        if !link.publish(BTreeSet::new()).await || !link.report(Report::Down(link.slot)).await {
            return;
        }
        match ended {
            Ended::Released => {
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
                if code == TOO_MANY_CONNECTIONS && !link.report(Report::Refused(code)).await {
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
    let connecting = Instant::now();
    let mut socket = match connect_async(&link.url).await {
        Ok((socket, _)) => socket,
        Err(error) => {
            return Ended::Failed(format!("the depth socket would not open: {error}"));
        }
    };
    let carrying = !link.want.borrow().instruments.is_empty();
    link.state
        .depth_connected(link.slot, elapsed_us(connecting), carrying);
    link.state.socket_opened(Socket::Depth(link.slot));
    if !link.report(Report::Opened(link.slot)).await {
        return Ended::Gone;
    }
    let mut live: BTreeSet<Subscription> = BTreeSet::new();
    let mut previous: Option<Instant> = None;

    loop {
        let next = link.want.borrow_and_update().clone();
        if !next.open {
            drop(socket.close(None).await);
            return Ended::Released;
        }
        if next.instruments != live {
            let (added, removed) = changes(&live, &next.instruments);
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
            link.waiting
                .subscribed(added.iter().filter_map(Subscription::key), Instant::now());
            live = next.instruments;
            if !link.publish(live.clone()).await {
                return Ended::Gone;
            }
        }

        tokio::select! {
            changed = link.want.changed() => {
                if changed.is_err() {
                    drop(socket.close(None).await);
                    return Ended::Gone;
                }
            }
            message = socket.next() => match message {
                None => return Ended::Failed("the depth socket ended".to_owned()),
                Some(Err(error)) => return Ended::Failed(format!("the depth socket failed: {error}")),
                Some(Ok(Message::Binary(data))) => {
                    if let Some(code) = received(link, &data, &mut previous) {
                        return Ended::Refused(code);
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

fn received(link: &Link, data: &[u8], previous: &mut Option<Instant>) -> Option<i16> {
    let arrived = Instant::now();
    let frame = decode_deep_frame(data);
    let disconnect = frame.disconnect;
    let packets = frame.packets.len();
    if disconnect.is_none() {
        link.waiting.offer(frame, arrived);
    }
    link.state.depth_frame(
        link.slot,
        &DepthFrame {
            bytes: data.len(),
            packets,
            gap_us: previous.map(|at| arrived.saturating_duration_since(at).as_micros() as u64),
            decode_us: elapsed_us(arrived),
            at_ms: now_millis(),
        },
    );
    *previous = Some(arrived);
    disconnect
}

async fn hold_for_the_budget(state: &EngineState, socket: Socket) {
    loop {
        let Admission::Wait { until_ms } = state.reserve_socket_slot(socket) else {
            return;
        };
        let left = until_ms.saturating_sub(state.socket_clock_ms());
        if left <= 0 {
            return;
        }
        state.socket_waited(socket, until_ms);
        tokio::time::sleep(Duration::from_millis(left as u64)).await;
    }
}

#[cfg(test)]
#[path = "../../tests/dhan/depth_ws.rs"]
mod tests;
