use super::*;

use crate::dhan::depth_slots::{DEPTH_SOCKETS_WITH_LIVE, MAX_DEPTH_CONNECTIONS};
use crate::dhan::sockets::DHAN_WEBSOCKETS;

fn live_full(engine: &EngineState) {
    engine.socket_opened(Socket::MainFeed);
    engine.socket_opened(Socket::OrderUpdate);
    for slot in 0..DEPTH_SOCKETS_WITH_LIVE {
        engine.socket_opened(Socket::Depth(slot));
    }
}

#[tokio::test(start_paused = true)]
async fn the_main_feed_takes_a_slot_the_lowest_ranked_depth_socket_gives_up() {
    let engine = EngineState::new();
    live_full(&engine);
    engine.socket_held(Socket::MainFeed, "the Dhan feed socket ended");
    assert_eq!(engine.snapshot().feed.sockets.counted, DHAN_WEBSOCKETS);

    let waiting = tokio::spawn({
        let engine = engine.clone();
        async move { wait_for_a_slot(&engine, Socket::MainFeed).await }
    });
    tokio::time::sleep(std::time::Duration::from_millis(10)).await;

    let asked = engine.depth_giving_way();
    assert_eq!(
        asked.iter().copied().collect::<Vec<usize>>(),
        vec![DEPTH_SOCKETS_WITH_LIVE - 1],
        "the lowest-ranked open depth socket gives way, which is the highest slot the pool fills \
         last: dynamic sockets before the base two"
    );
    assert_eq!(engine.snapshot().feed.sockets.gave_way, 1);

    engine.socket_closed_cleanly(Socket::Depth(DEPTH_SOCKETS_WITH_LIVE - 1));
    let admitted = tokio::time::timeout(std::time::Duration::from_secs(1), waiting)
        .await
        .expect("the close lets the feed in")
        .expect("the task finished");

    assert!(
        engine.snapshot().feed.sockets.counted <= DHAN_WEBSOCKETS,
        "no plan ever makes six"
    );
    drop(admitted);
    assert!(
        engine.depth_giving_way().is_empty(),
        "the slot is released once the feed is in, so the pool may reopen it"
    );
}

#[tokio::test(start_paused = true)]
async fn a_close_that_does_not_confirm_counts_as_held_and_the_next_socket_gives_way() {
    let engine = EngineState::new();
    live_full(&engine);
    engine.socket_held(Socket::MainFeed, "the Dhan feed socket ended");

    let waiting = tokio::spawn({
        let engine = engine.clone();
        async move { wait_for_a_slot(&engine, Socket::MainFeed).await }
    });
    tokio::time::sleep(std::time::Duration::from_millis(
        (CLOSE_WAIT_MILLIS + 500) as u64,
    ))
    .await;

    let published = engine.snapshot();
    assert_eq!(
        published.feed.sockets.unconfirmed_closes, 1,
        "the first close never confirmed, so its slot counts as held for the 40 s window"
    );
    assert!(
        published.feed.sockets.giving_way.len() >= 2,
        "the next depth socket gives way rather than the engine asking Dhan for a sixth: {:?}",
        published.feed.sockets.giving_way
    );
    assert!(
        published.feed.sockets.counted <= DHAN_WEBSOCKETS,
        "counted {} of {DHAN_WEBSOCKETS}",
        published.feed.sockets.counted
    );
    waiting.abort();
}

#[tokio::test(start_paused = true)]
async fn the_feed_waits_for_a_window_only_when_no_depth_socket_is_left_to_give_way() {
    let engine = EngineState::new();
    engine.socket_opened(Socket::MainFeed);
    engine.socket_opened(Socket::OrderUpdate);
    for slot in 0..MAX_DEPTH_CONNECTIONS {
        engine.socket_opened(Socket::Depth(slot));
        engine.socket_held(Socket::Depth(slot), "the depth socket ended");
    }
    engine.socket_held(Socket::MainFeed, "the Dhan feed socket ended");

    let waiting = tokio::spawn({
        let engine = engine.clone();
        async move { wait_for_a_slot(&engine, Socket::MainFeed).await }
    });
    tokio::time::sleep(std::time::Duration::from_millis(50)).await;

    let published = engine.snapshot();
    assert!(
        published.feed.sockets.giving_way.is_empty(),
        "every depth socket is already held, so there is nothing to ask for"
    );
    assert!(
        published.feed.sockets.waits >= 1,
        "the wait is recorded: the feed is down and the engine says why it is not reconnecting"
    );
    waiting.abort();
}
