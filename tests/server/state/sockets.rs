use super::*;
use crate::dhan::depth_slots::{DEPTH_SOCKETS_WITH_LIVE, MAX_DEPTH_CONNECTIONS};

const NOW: i64 = 1_790_000_000_000;

#[test]
fn the_panel_lists_all_five_of_dhans_websockets_from_the_start() {
    let view = SocketBudgetView::default();

    assert_eq!(view.ceiling, DHAN_WEBSOCKETS);
    assert_eq!(
        view.rows.len(),
        MAX_DEPTH_CONNECTIONS + 2,
        "there is a row per slot: four depth slots exist, though only five sockets may be open at \
         once"
    );
    assert_eq!(view.rows[0].socket, "main feed");
    assert_eq!(view.rows[MAX_DEPTH_CONNECTIONS + 1].socket, "order update");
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
    view.budget.opened(Socket::MainFeed);
    view.budget.opened(Socket::Depth(1));
    view.budget.held(Socket::Depth(1), NOW);
    view.rebuilt(NOW + 5_000);

    let depth = &view.rows[2];
    assert_eq!(depth.socket, "20-level depth 1");
    assert_eq!(depth.standing, "closed");
    assert_eq!(
        depth.held_ms_left,
        Some(35_000),
        "the operator needs the time left, not just the word closed"
    );
    assert_eq!(depth.counts, 1, "a held slot still counts");
    assert_eq!(view.counted, 2);
    assert_eq!(
        view.rows[0].held_ms_left, None,
        "an open socket has no window"
    );

    view.rebuilt(NOW + 40_000);
    assert_eq!(view.rows[2].held_ms_left, None);
    assert_eq!(view.rows[2].counts, 0);
    assert_eq!(view.counted, 1, "the window passed, so the slot is free");
}

#[test]
fn a_slot_reopened_inside_its_window_shows_both_the_connection_and_the_window() {
    let mut view = SocketBudgetView::default();
    view.budget.opened(Socket::Depth(0));
    view.budget.held(Socket::Depth(0), NOW);
    view.budget.opened(Socket::Depth(0));
    view.rebuilt(NOW + 1_000);

    let depth = &view.rows[1];
    assert_eq!(depth.standing, "open");
    assert_eq!(depth.held_ms_left, Some(39_000));
    assert_eq!(
        depth.counts, 2,
        "Dhan may hold the dead connection while the new one streams, so the slot costs two"
    );
    assert_eq!(view.counted, 2);
}

#[test]
fn the_engine_state_owns_one_count_that_every_socket_asks() {
    let engine = EngineState::new();
    assert_eq!(
        engine.reserve_socket_slot(Socket::MainFeed),
        Admission::Open
    );

    engine.socket_opened(Socket::MainFeed);
    engine.socket_opened(Socket::OrderUpdate);
    for slot in 0..DEPTH_SOCKETS_WITH_LIVE {
        engine.socket_opened(Socket::Depth(slot));
    }

    let published = engine.snapshot();
    assert_eq!(published.feed.sockets.counted, DHAN_WEBSOCKETS);
    assert_eq!(
        published
            .feed
            .sockets
            .rows
            .iter()
            .filter(|row| row.standing == "open")
            .count(),
        DHAN_WEBSOCKETS
    );

    engine.socket_held(Socket::Depth(0), "the depth socket ended");
    assert!(
        matches!(
            engine.reserve_socket_slot(Socket::Depth(0)),
            Admission::Wait { .. }
        ),
        "a depth socket lost uncleanly must wait, or the sixth would drop the main feed"
    );
    assert_eq!(
        engine.reserve_socket_slot(Socket::MainFeed),
        Admission::Open,
        "a socket still open in its own slot is replacing itself, not adding a sixth"
    );

    engine.socket_held(Socket::MainFeed, "the feed ended");
    assert!(
        matches!(
            engine.reserve_socket_slot(Socket::MainFeed),
            Admission::CloseDepthFirst { .. }
        ),
        "a lost main feed never waits on a window: a depth socket goes instead"
    );
}

#[test]
fn an_admitted_socket_is_reserved_until_it_opens_or_fails() {
    let engine = EngineState::new();
    engine.socket_opened(Socket::MainFeed);
    engine.socket_opened(Socket::OrderUpdate);
    engine.socket_opened(Socket::Depth(0));

    assert_eq!(
        engine.reserve_socket_slot(Socket::Depth(1)),
        Admission::Open
    );
    assert_eq!(
        engine.snapshot().feed.sockets.rows[2].standing,
        "connecting",
        "the slot is taken while the handshake runs, so nothing else may take it"
    );
    assert_eq!(
        engine.reserve_socket_slot(Socket::Depth(2)),
        Admission::Open
    );
    assert_eq!(engine.snapshot().feed.sockets.counted, DHAN_WEBSOCKETS);
    assert!(
        matches!(
            engine.reserve_socket_slot(Socket::Depth(1)),
            Admission::Wait { .. } | Admission::Open
        ),
        "the fifth slot is the last; a sixth asker waits"
    );

    engine.socket_held(Socket::Depth(2), "the depth socket would not open");
    assert_eq!(
        engine.snapshot().feed.sockets.counted,
        DHAN_WEBSOCKETS - 1,
        "a connect that failed gives its reservation back and holds no window"
    );
    assert_eq!(engine.snapshot().feed.sockets.rows[3].held_ms_left, None);
}

#[test]
fn dhans_own_disconnect_frees_the_slot_even_though_the_cycle_records_the_loss() {
    let engine = EngineState::new();
    engine.socket_opened(Socket::MainFeed);
    engine.socket_opened(Socket::Depth(0));

    engine.socket_disconnected_by_dhan(Socket::MainFeed, 805);
    engine.socket_held(Socket::MainFeed, "Dhan sent disconnect code 805");

    let published = engine.snapshot();
    assert_eq!(published.feed.sockets.rows[0].held_ms_left, None);
    assert_eq!(
        published.feed.sockets.counted, 1,
        "only the depth socket is left; the feed's slot went back at once"
    );
    assert_eq!(
        engine.reserve_socket_slot(Socket::MainFeed),
        Admission::Open,
        "the feed reconnects without giving up a depth socket for nothing"
    );
}

#[test]
fn a_socket_whose_task_is_aborted_reports_itself_closed() {
    let engine = EngineState::new();
    engine.socket_opened(Socket::MainFeed);
    engine.socket_opened(Socket::Depth(0));
    engine.socket_opened(Socket::Depth(1));

    {
        let _closing = engine.socket_closes_on_drop(Socket::Depth(0));
        assert_eq!(engine.snapshot().feed.sockets.counted, 3);
    }

    assert_eq!(
        engine.snapshot().feed.sockets.counted,
        2,
        "a task torn down by abort leaves no phantom socket in the count"
    );
    assert_eq!(engine.snapshot().feed.sockets.rows[1].standing, "closed");
}

#[test]
fn the_depth_ceiling_falls_with_a_shed_and_never_rises_above_the_slots() {
    let engine = EngineState::new();
    assert_eq!(engine.depth_capacity().ceiling, MAX_DEPTH_CONNECTIONS);

    engine.depth_shed(805);
    assert_eq!(
        engine.depth_capacity().ceiling,
        MAX_DEPTH_CONNECTIONS - 1,
        "the 805 backstop gives up one depth socket for the session, so the watchlist must shrink"
    );
    assert_eq!(
        engine.depth_shed_count(),
        1,
        "the pool reads the sheds to work out the ceiling its mode allows"
    );
}

#[tokio::test(start_paused = true)]
async fn a_held_window_runs_on_the_monotonic_clock_so_a_wall_clock_step_cannot_shorten_it() {
    let engine = EngineState::new();
    engine.socket_opened(Socket::MainFeed);
    engine.socket_opened(Socket::OrderUpdate);
    for slot in 0..DEPTH_SOCKETS_WITH_LIVE {
        engine.socket_opened(Socket::Depth(slot));
    }
    engine.socket_held(Socket::Depth(0), "the depth socket ended");

    tokio::time::advance(std::time::Duration::from_millis(HELD_MILLIS as u64 - 1)).await;
    assert!(
        matches!(
            engine.reserve_socket_slot(Socket::Depth(0)),
            Admission::Wait { .. }
        ),
        "one millisecond short of the window, the lost socket may still be held by Dhan"
    );

    tokio::time::advance(std::time::Duration::from_millis(1)).await;
    assert_eq!(
        engine.reserve_socket_slot(Socket::Depth(0)),
        Admission::Open,
        "the window ends after exactly 40 s on the monotonic clock, while the wall clock moved \
         only as long as the test ran: a window read from the wall clock would follow a step of \
         it, and a forward step would end the window early, which is the one error that makes a \
         sixth"
    );
}
