use super::*;

const NOW: i64 = 1_790_000_000_000;

fn full() -> Budget {
    let mut budget = Budget::default();
    budget.opened(Socket::MainFeed);
    budget.opened(Socket::OrderUpdate);
    for slot in 0..MAX_DEPTH_CONNECTIONS {
        budget.opened(Socket::Depth(slot));
    }
    budget
}

#[test]
fn the_operators_budget_is_five_and_all_five_are_counted() {
    let budget = full();
    assert_eq!(
        budget.counted(NOW),
        DHAN_WEBSOCKETS,
        "one main feed, three depth sockets and the order update socket fill Dhan's five"
    );
}

#[test]
fn a_depth_socket_that_would_make_six_waits_for_the_held_window_to_end() {
    let mut budget = full();
    budget.held(Socket::Depth(1), NOW);

    assert_eq!(
        budget.counted(NOW),
        DHAN_WEBSOCKETS,
        "a socket lost without a clean close still counts, because Dhan may hold it open"
    );
    assert_eq!(
        budget.admits(Socket::Depth(1), NOW),
        Admission::Wait {
            until_ms: NOW + HELD_MILLIS
        },
        "reconnecting inside the window would make six, and Dhan drops the first socket, which \
         is the main feed"
    );
    assert_eq!(
        budget.admits(Socket::Depth(1), NOW + HELD_MILLIS),
        Admission::Open,
        "once Dhan's ping timeout has passed the slot is free again"
    );
}

#[test]
fn a_clean_close_frees_the_slot_at_once() {
    let mut budget = full();
    budget.closed_cleanly(Socket::Depth(2));

    assert_eq!(budget.counted(NOW), DHAN_WEBSOCKETS - 1);
    assert_eq!(
        budget.admits(Socket::Depth(2), NOW),
        Admission::Open,
        "a close frame either way, or Dhan's own disconnect code, means the socket is gone"
    );
}

#[test]
fn the_main_feed_and_the_order_socket_never_wait_on_a_window() {
    let mut budget = full();
    budget.held(Socket::MainFeed, NOW);

    assert_eq!(
        budget.admits(Socket::MainFeed, NOW),
        Admission::CloseDepthFirst {
            slot: MAX_DEPTH_CONNECTIONS - 1
        },
        "the feed is what the engine is for, so the lowest-ranked depth socket goes instead"
    );

    let mut waiting = full();
    waiting.held(Socket::OrderUpdate, NOW);
    assert_eq!(
        waiting.admits(Socket::OrderUpdate, NOW),
        Admission::CloseDepthFirst {
            slot: MAX_DEPTH_CONNECTIONS - 1
        },
        "an order update the engine cannot hear is worse than a box without its 20-level book"
    );
}

#[test]
fn the_depth_socket_given_up_is_the_lowest_ranked_one_still_open() {
    let mut budget = full();
    budget.held(Socket::MainFeed, NOW);
    budget.closed_cleanly(Socket::Depth(2));
    budget.opened(Socket::Depth(2));
    budget.held(Socket::Depth(2), NOW);

    assert_eq!(
        budget.admits(Socket::MainFeed, NOW),
        Admission::CloseDepthFirst { slot: 1 },
        "a held socket is not open, so the highest open slot is the one to close; the pool fills \
         slot 0 first, so the last open slot carries the lowest-ranked contracts"
    );
}

#[test]
fn paper_with_the_order_socket_closed_leaves_a_slot_free_so_nothing_waits() {
    let mut budget = full();
    budget.closed_cleanly(Socket::OrderUpdate);
    budget.held(Socket::Depth(0), NOW);

    assert_eq!(budget.counted(NOW), DHAN_WEBSOCKETS - 1);
    assert_eq!(
        budget.admits(Socket::Depth(0), NOW),
        Admission::Open,
        "with the order stream closed there is a spare, so a lost depth socket reconnects at once"
    );
}

#[test]
fn a_feed_with_nothing_left_to_close_waits_a_bounded_time_rather_than_making_six() {
    let mut budget = Budget::default();
    budget.held(Socket::MainFeed, NOW);
    budget.opened(Socket::OrderUpdate);
    for slot in 0..MAX_DEPTH_CONNECTIONS {
        budget.held(Socket::Depth(slot), NOW);
    }

    assert_eq!(budget.counted(NOW), DHAN_WEBSOCKETS);
    assert_eq!(
        budget.admits(Socket::MainFeed, NOW),
        Admission::Wait {
            until_ms: NOW + HELD_MILLIS
        },
        "there is no open depth socket to give up, so the only honest answer is the window"
    );
}

#[test]
fn a_socket_asking_for_its_own_slot_does_not_count_itself() {
    let mut budget = full();
    budget.closed_cleanly(Socket::Depth(0));
    budget.opened(Socket::Depth(0));

    assert_eq!(
        budget.admits(Socket::Depth(0), NOW),
        Admission::Open,
        "a socket already open in its slot is replacing itself, not adding a sixth"
    );
}
