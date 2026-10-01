use std::sync::Arc;

use tokio::sync::watch;

use super::session::Session;
use crate::box_arbitrage::watcher::watchlist::Watched;
use crate::dhan::depth_slots::Capacity;
use crate::dhan::depth_waiting::Waiting;
use crate::dhan::depth_ws::{self, DepthPool, LiveSlots};
use crate::server::state::{EngineState, EventKind};

pub(crate) struct Channels {
    pub(crate) watchlist: watch::Receiver<Arc<Watched>>,
    pub(crate) capacity: Arc<watch::Sender<Capacity>>,
    pub(crate) live: Arc<watch::Sender<LiveSlots>>,
    pub(crate) waiting: Arc<Waiting>,
}

pub(crate) async fn run(
    engine: EngineState,
    mut sessions: watch::Receiver<Option<Session>>,
    channels: Channels,
) {
    loop {
        let session = sessions.borrow_and_update().clone();
        let Some(session) = session else {
            if sessions.changed().await.is_err() {
                return;
            }
            continue;
        };
        let pooling = depth_ws::run(DepthPool {
            url: session.depth_url.clone(),
            exposure: session.exposure.clone(),
            watchlist: channels.watchlist.clone(),
            capacity: Arc::clone(&channels.capacity),
            live: Arc::clone(&channels.live),
            waiting: Arc::clone(&channels.waiting),
            state: engine.clone(),
            enabled: engine.depth_feed_changes(),
        });
        tokio::pin!(pooling);
        loop {
            tokio::select! {
                () = &mut pooling => {
                    if sessions.changed().await.is_err() {
                        return;
                    }
                    break;
                }
                changed = sessions.changed() => {
                    if changed.is_err() {
                        return;
                    }
                    let next = sessions.borrow_and_update().clone();
                    if next.is_some_and(|next| next.opens_the_same_sockets(&session)) {
                        continue;
                    }
                    engine.note(
                        EventKind::Feed,
                        "the Dhan session changed, so the 20-level depth sockets reopen on the \
                         new credentials; a main-feed reconnect on the same session leaves them \
                         streaming",
                    );
                    break;
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/server/engine/depth_feed.rs"]
mod tests;
