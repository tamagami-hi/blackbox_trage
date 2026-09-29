use std::sync::Arc;
use std::time::Duration;

use tokio::sync::watch;

use crate::box_arbitrage::execution::orders::Exposure;
use crate::dhan::order_stream::{self, Endpoint};
use crate::dhan::sockets::Socket;
use crate::server::state::{EngineState, EventKind};

#[derive(Clone)]
pub(crate) struct Session {
    pub(crate) endpoint: Endpoint,
    pub(crate) tail: Duration,
    pub(crate) exposure: watch::Receiver<Arc<Exposure>>,
}

impl Session {
    pub(crate) fn serves_the_same(&self, other: &Self) -> bool {
        self.endpoint == other.endpoint
            && self.tail == other.tail
            && self.exposure.same_channel(&other.exposure)
    }
}

pub(crate) async fn run(engine: EngineState, mut sessions: watch::Receiver<Option<Session>>) {
    loop {
        let session = sessions.borrow_and_update().clone();
        let Some(session) = session else {
            if sessions.changed().await.is_err() {
                return;
            }
            continue;
        };
        let forwarding = engine.clone();
        let reporting = engine.clone();
        let standing = engine.clone();
        let serving = order_stream::run(
            session.endpoint,
            session.tail,
            session.exposure,
            move |update| {
                if let Err(detail) = forwarding.forward_update(update) {
                    eprintln!("an order stream update did not reach the executioner: {detail}");
                }
            },
            move |detail| {
                eprintln!("{detail}");
                reporting.note(EventKind::Problem, detail);
            },
            move |held| match held {
                order_stream::Standing::Opened => standing.socket_opened(Socket::OrderUpdate),
                order_stream::Standing::ClosedCleanly => {
                    standing.socket_closed_cleanly(Socket::OrderUpdate);
                }
                order_stream::Standing::Held => {
                    standing.socket_held(Socket::OrderUpdate, "the order update stream dropped");
                }
            },
        );
        tokio::pin!(serving);
        tokio::select! {
            () = &mut serving => {
                if sessions.changed().await.is_err() {
                    return;
                }
            }
            changed = sessions.changed() => {
                if changed.is_err() {
                    return;
                }
            }
        }
        engine.note(
            EventKind::Feed,
            "the Dhan session changed, so the order update socket follows it rather than keeping \
             a token Dhan has retired or an exposure channel the day has closed",
        );
    }
}

#[cfg(test)]
#[path = "../../../tests/server/engine/order_updates.rs"]
mod tests;
