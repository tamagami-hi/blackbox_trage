use super::*;
use crate::dhan::depth_slots::MAX_DEPTH_CONNECTIONS;

#[test]
fn the_panel_lists_all_five_of_dhans_websockets_from_the_start() {
    let view = SocketBudgetView::default();

    assert_eq!(view.ceiling, DHAN_WEBSOCKETS);
    assert_eq!(
        view.rows.len(),
        DHAN_WEBSOCKETS,
        "the operator must see every socket the budget counts, not only the open ones"
    );
    assert_eq!(view.rows[0].socket, "main feed");
    assert_eq!(view.rows[DHAN_WEBSOCKETS - 1].socket, "order update");
    assert!(
        view.rows.iter().all(|row| row.standing == "closed"),
        "nothing is open before the engine connects"
    );
    assert_eq!(view.counted, 0);
    assert_eq!(view.held_millis, 40_000);
}

#[test]
fn a_held_socket_shows_the_time_it_has_left() {
    let mut view = SocketBudgetView::default();
    let now = 1_790_000_000_000;
    view.budget.opened(Socket::MainFeed);
    view.budget.held(Socket::Depth(1), now);
    view.rebuilt(now + 5_000);

    let depth = &view.rows[2];
    assert_eq!(depth.socket, "20-level depth 1");
    assert_eq!(depth.standing, "held");
    assert_eq!(
        depth.held_ms_left,
        Some(35_000),
        "the operator needs the time left, not just the word held"
    );
    assert_eq!(view.counted, 2, "a held socket still counts");
    assert_eq!(
        view.rows[0].held_ms_left, None,
        "an open socket has no window"
    );

    view.rebuilt(now + 40_000);
    assert_eq!(view.rows[2].standing, "closed");
    assert_eq!(view.counted, 1, "the window passed, so the slot is free");
}

#[test]
fn the_engine_state_owns_one_count_that_every_socket_asks() {
    let engine = EngineState::new();
    assert_eq!(engine.socket_admits(Socket::MainFeed), Admission::Open);

    engine.socket_opened(Socket::MainFeed);
    engine.socket_opened(Socket::OrderUpdate);
    for slot in 0..MAX_DEPTH_CONNECTIONS {
        engine.socket_opened(Socket::Depth(slot));
    }

    let published = engine.snapshot();
    assert_eq!(published.feed.sockets.counted, DHAN_WEBSOCKETS);
    assert!(
        published
            .feed
            .sockets
            .rows
            .iter()
            .all(|row| row.standing == "open")
    );

    engine.socket_held(Socket::Depth(0), "the depth socket ended");
    assert!(
        matches!(
            engine.socket_admits(Socket::Depth(0)),
            Admission::Wait { .. }
        ),
        "a depth socket lost uncleanly must wait, or the sixth would drop the main feed"
    );
    assert_eq!(
        engine.socket_admits(Socket::MainFeed),
        Admission::Open,
        "a socket still open in its own slot is replacing itself, not adding a sixth"
    );

    engine.socket_held(Socket::MainFeed, "the feed ended");
    assert!(
        matches!(
            engine.socket_admits(Socket::MainFeed),
            Admission::CloseDepthFirst { .. }
        ),
        "a lost main feed never waits on a window: a depth socket goes instead"
    );

    engine.socket_closed_cleanly(Socket::OrderUpdate);
    assert_eq!(
        engine.socket_admits(Socket::Depth(0)),
        Admission::Open,
        "paper, with the order stream closed, leaves a slot free so nothing waits"
    );
}

#[test]
fn the_depth_sockets_in_force_fall_with_a_shed_and_never_rise_above_the_slots() {
    let engine = EngineState::new();
    assert_eq!(engine.depth_sockets_in_force(), MAX_DEPTH_CONNECTIONS);

    engine.depth_shed(805);
    assert_eq!(
        engine.depth_sockets_in_force(),
        MAX_DEPTH_CONNECTIONS - 1,
        "the 805 backstop gives up one depth socket for the session, so the watchlist must shrink"
    );
}
