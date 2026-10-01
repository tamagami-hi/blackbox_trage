use super::*;

const NOW: i64 = 1_790_000_000_000;

#[test]
fn the_panel_lists_the_main_feed_and_the_order_socket_from_the_start() {
    let view = SocketBudgetView::default();

    assert_eq!(view.ceiling, DHAN_WEBSOCKETS);
    assert_eq!(view.rows.len(), 2);
    assert_eq!(view.rows[0].socket, "main feed");
    assert_eq!(view.rows[1].socket, "order update");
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
    view.budget.opened(Socket::OrderUpdate);
    view.budget.held(Socket::OrderUpdate, NOW);
    view.rebuilt(NOW + 5_000);

    let order = &view.rows[1];
    assert_eq!(order.standing, "closed");
    assert_eq!(
        order.held_ms_left,
        Some(35_000),
        "the operator needs the time left, not just the word closed"
    );
    assert_eq!(order.counts, 1, "a held slot still counts");
    assert_eq!(view.counted, 2);
    assert_eq!(
        view.rows[0].held_ms_left, None,
        "an open socket has no window"
    );

    view.rebuilt(NOW + 40_000);
    assert_eq!(view.rows[1].held_ms_left, None);
    assert_eq!(view.counted, 1, "the window passed, so the slot is free");
}

#[test]
fn dhans_own_disconnect_frees_the_slot_even_though_the_cycle_records_the_loss() {
    let engine = EngineState::new();
    engine.socket_opened(Socket::MainFeed);
    engine.socket_opened(Socket::OrderUpdate);

    engine.socket_disconnected_by_dhan(Socket::MainFeed, 805);
    engine.socket_held(Socket::MainFeed, "Dhan sent disconnect code 805");

    let published = engine.snapshot();
    assert_eq!(published.feed.sockets.rows[0].held_ms_left, None);
    assert_eq!(
        published.feed.sockets.counted, 1,
        "only the order socket is left; the feed's slot went back at once"
    );
}

#[test]
fn a_reserved_socket_counts_until_it_opens_or_fails() {
    let engine = EngineState::new();
    engine.reserve_socket_slot(Socket::MainFeed);
    assert_eq!(engine.snapshot().feed.sockets.counted, 1);
    assert_eq!(
        engine.snapshot().feed.sockets.rows[0].standing,
        "connecting"
    );

    engine.socket_held(Socket::MainFeed, "the feed would not open");
    assert_eq!(
        engine.snapshot().feed.sockets.counted,
        0,
        "a socket that never opened holds no window"
    );
}

#[tokio::test(start_paused = true)]
async fn a_held_window_runs_on_the_monotonic_clock_so_a_wall_clock_step_cannot_shorten_it() {
    let engine = EngineState::new();
    engine.socket_opened(Socket::MainFeed);
    engine.socket_held(Socket::MainFeed, "the feed ended");

    tokio::time::advance(std::time::Duration::from_millis(HELD_MILLIS as u64 - 1)).await;
    engine.reserve_socket_slot(Socket::MainFeed);
    assert_eq!(
        engine.snapshot().feed.sockets.counted,
        2,
        "one millisecond short of the window, the lost socket may still be held by Dhan"
    );

    tokio::time::advance(std::time::Duration::from_millis(1)).await;
    engine.socket_opened(Socket::MainFeed);
    assert_eq!(
        engine.snapshot().feed.sockets.counted,
        1,
        "the window ends after exactly 40 s on the monotonic clock"
    );
}
