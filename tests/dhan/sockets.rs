use super::*;

const NOW: i64 = 1_790_000_000_000;

fn both_open() -> Budget {
    let mut budget = Budget::default();
    budget.opened(Socket::MainFeed);
    budget.opened(Socket::OrderUpdate);
    budget
}

#[test]
fn the_main_feed_and_the_order_socket_are_all_the_engine_opens() {
    let budget = both_open();
    assert_eq!(budget.counted(NOW), 2);
    assert!(
        budget.counted(NOW) * 2 <= DHAN_WEBSOCKETS,
        "even with both inside their held windows the engine stays within Dhan's five"
    );
}

#[test]
fn a_socket_lost_without_a_clean_close_counts_for_its_window() {
    let mut budget = both_open();
    assert!(budget.held(Socket::MainFeed, NOW));
    budget.reserve(Socket::MainFeed);

    assert_eq!(
        budget.counted(NOW),
        3,
        "the reconnect counts beside the connection Dhan may still be holding"
    );
    assert_eq!(budget.counted(NOW + HELD_MILLIS), 2);
}

#[test]
fn a_connect_that_never_opened_holds_no_slot() {
    let mut budget = Budget::default();
    budget.reserve(Socket::OrderUpdate);

    assert!(
        !budget.held(Socket::OrderUpdate, NOW),
        "a socket that never opened cannot be held: Dhan has nothing to hold open"
    );
    assert_eq!(budget.slot_of(Socket::OrderUpdate).stale_until(NOW), None);
    assert_eq!(budget.counted(NOW), 0);
}

#[test]
fn a_clean_close_or_dhans_own_disconnect_frees_the_slot_at_once() {
    let mut budget = both_open();
    budget.closed_cleanly(Socket::MainFeed);

    assert!(!budget.held(Socket::MainFeed, NOW));
    assert_eq!(budget.slot_of(Socket::MainFeed).stale_until(NOW), None);
    assert_eq!(budget.counted(NOW), 1);
}

#[test]
fn reserving_an_open_socket_leaves_it_open() {
    let mut budget = both_open();
    budget.reserve(Socket::MainFeed);
    assert_eq!(budget.slot_of(Socket::MainFeed).standing, Standing::Open);
}

#[test]
fn the_held_window_is_labelled_unverified_like_every_other_undocumented_figure() {
    assert!(HELD_EVIDENCE.ends_with("-unverified"), "{HELD_EVIDENCE}");
}
