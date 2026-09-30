use super::*;

use crate::dhan::depth_slots::DEPTH_SOCKETS_WITH_LIVE;

const NOW: i64 = 1_790_000_000_000;

const LIVE_DEPTH_SOCKETS: usize = DEPTH_SOCKETS_WITH_LIVE;
const LAST_LIVE_DEPTH_SLOT: usize = LIVE_DEPTH_SOCKETS - 1;

fn full() -> Budget {
    let mut budget = Budget::default();
    budget.opened(Socket::MainFeed);
    budget.opened(Socket::OrderUpdate);
    for slot in 0..LIVE_DEPTH_SOCKETS {
        budget.opened(Socket::Depth(slot));
    }
    budget
}

fn paper() -> Budget {
    let mut budget = Budget::default();
    budget.opened(Socket::MainFeed);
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
        "one main feed, three depth sockets and the order update socket fill Dhan's five in live"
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
fn a_slot_reopened_inside_its_window_keeps_counting_the_connection_dhan_may_still_hold() {
    let mut budget = paper();
    budget.closed_cleanly(Socket::Depth(3));
    budget.held(Socket::Depth(1), NOW);
    assert_eq!(
        budget.counted(NOW),
        4,
        "paper counts the main feed, two live depth sockets and the lost one's window"
    );
    assert_eq!(
        budget.admits(Socket::Depth(1), NOW),
        Admission::Open,
        "with the order socket closed there is a spare, so the slot may reopen at once"
    );

    budget.opened(Socket::Depth(1));

    assert_eq!(
        budget.counted(NOW),
        DHAN_WEBSOCKETS,
        "the new connection counts beside the one Dhan may still be holding, which is five"
    );
    assert_eq!(
        budget.admits(Socket::OrderUpdate, NOW),
        Admission::CloseDepthFirst { slot: 2 },
        "live turning on must not make Dhan's sixth, which would drop the main feed"
    );
    assert_eq!(
        budget.counted(NOW + HELD_MILLIS),
        4,
        "once the window ends only the live connections count"
    );
}

#[test]
fn admission_reserves_the_slot_so_two_sockets_cannot_open_into_a_sixth() {
    let mut budget = paper();
    budget.closed_cleanly(Socket::Depth(1));
    budget.closed_cleanly(Socket::Depth(2));
    budget.closed_cleanly(Socket::Depth(3));
    budget.opened(Socket::OrderUpdate);

    assert_eq!(budget.counted(NOW), 3);
    assert_eq!(budget.reserve(Socket::Depth(1), NOW), Admission::Open);
    assert_eq!(
        budget.counted(NOW),
        4,
        "a slot being connected counts, because Dhan counts the handshake"
    );
    assert_eq!(budget.reserve(Socket::Depth(2), NOW), Admission::Open);
    assert_eq!(budget.counted(NOW), DHAN_WEBSOCKETS);

    budget.closed_cleanly(Socket::Depth(1));
    budget.opened(Socket::Depth(1));
    budget.opened(Socket::Depth(2));
    assert_eq!(
        budget.counted(NOW),
        DHAN_WEBSOCKETS,
        "both reservations became connections, which is five, not six"
    );
    assert_eq!(
        budget.reserve(Socket::MainFeed, NOW),
        Admission::Open,
        "the main feed's own slot is not counted against itself"
    );
    assert_eq!(
        budget.slot_of(Socket::MainFeed).standing,
        Standing::Open,
        "a socket already open stays open when it asks, so a later loss still holds its slot"
    );
}

#[test]
fn a_connect_that_never_opened_holds_no_slot() {
    let mut budget = paper();
    budget.closed_cleanly(Socket::Depth(2));
    budget.closed_cleanly(Socket::Depth(3));
    assert_eq!(budget.reserve(Socket::Depth(2), NOW), Admission::Open);

    assert!(
        !budget.held(Socket::Depth(2), NOW),
        "a socket that never opened cannot be held: Dhan has nothing to hold open"
    );
    assert_eq!(budget.slot_of(Socket::Depth(2)).stale_until(NOW), None);
    assert_eq!(
        budget.counted(NOW),
        3,
        "the failed reservation is given back at once"
    );
    drop(paper());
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
fn dhans_own_disconnect_of_the_main_feed_frees_its_slot_rather_than_holding_it() {
    let mut budget = full();
    budget.closed_cleanly(Socket::MainFeed);

    assert!(
        !budget.held(Socket::MainFeed, NOW),
        "Dhan said it closed the socket, so the loss that follows must not open a window"
    );
    assert_eq!(budget.slot_of(Socket::MainFeed).stale_until(NOW), None);
    assert_eq!(
        budget.admits(Socket::MainFeed, NOW),
        Admission::Open,
        "the feed reconnects at once and gives up no depth socket for nothing"
    );
}

#[test]
fn the_main_feed_and_the_order_socket_never_wait_on_a_window() {
    let mut budget = full();
    budget.held(Socket::MainFeed, NOW);

    assert_eq!(
        budget.admits(Socket::MainFeed, NOW),
        Admission::CloseDepthFirst {
            slot: LAST_LIVE_DEPTH_SLOT
        },
        "the feed is what the engine is for, so the lowest-ranked depth socket goes instead"
    );

    let mut waiting = full();
    waiting.held(Socket::OrderUpdate, NOW);
    assert_eq!(
        waiting.admits(Socket::OrderUpdate, NOW),
        Admission::CloseDepthFirst {
            slot: LAST_LIVE_DEPTH_SLOT
        },
        "an order update the engine cannot hear is worse than a box without its 20-level book"
    );
}

#[test]
fn the_depth_socket_given_up_is_the_lowest_ranked_one_still_open() {
    let mut budget = full();
    budget.held(Socket::MainFeed, NOW);
    budget.held(Socket::Depth(LAST_LIVE_DEPTH_SLOT), NOW);

    assert_eq!(
        budget.admits(Socket::MainFeed, NOW),
        Admission::CloseDepthFirst { slot: 1 },
        "a held socket is not open, so the highest open slot is the one to close; the pool fills \
         slot 0 first, so the last open slot carries the lowest-ranked contracts"
    );
}

#[test]
fn paper_with_the_order_socket_closed_leaves_a_slot_free_so_nothing_waits() {
    let mut budget = paper();
    budget.closed_cleanly(Socket::Depth(3));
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
    budget.opened(Socket::MainFeed);
    budget.held(Socket::MainFeed, NOW);
    budget.opened(Socket::OrderUpdate);
    for slot in 0..LIVE_DEPTH_SOCKETS {
        budget.opened(Socket::Depth(slot));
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
    let budget = full();

    assert_eq!(
        budget.admits(Socket::Depth(0), NOW),
        Admission::Open,
        "a socket already open in its slot is replacing itself, not adding a sixth"
    );
}

#[test]
fn the_held_window_is_labelled_unverified_like_every_other_undocumented_figure() {
    assert!(
        HELD_EVIDENCE.ends_with("-unverified"),
        "40s is Dhan's documented ping timeout, but that it keeps a lost socket for exactly that \
         long is not: {HELD_EVIDENCE}"
    );
}
