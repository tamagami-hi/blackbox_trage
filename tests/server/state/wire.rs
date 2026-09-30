use super::*;

fn distinct() -> Coverage {
    Coverage {
        contracts_live: 1,
        depth_live: 2,
        updated_last_second: 3,
        updates_last_second: 4,
        updates_this_tick: 5,
        sweep_seen: 6,
        sweeps_completed: 7,
        activity: Staleness {
            oldest_at_us: Some(8),
            missing: 9,
            tracked: 10,
        },
        books: Staleness {
            oldest_at_us: None,
            missing: 11,
            tracked: 12,
        },
        packets: 13,
        unsupported: 14,
        unrouted: 15,
        malformed: 16,
        length_mismatch: 17,
        depth_unordered: 18,
        negative_quantity: 19,
        deep_packets: 20,
        deep_routed: 21,
        deep_unrouted: 22,
        deep_malformed: 23,
        deep_unordered: 24,
        deep_superseded: 25,
        deep_books: 26,
        deep_length_mismatch: 27,
        deep_unknown_segment: 28,
        deep_unsupported: 29,
        deep_compared: 30,
    }
}

#[test]
fn every_coverage_field_crosses_the_cells_unchanged() {
    let cells = CoverageCells::default();
    cells.store(&distinct());
    assert_eq!(
        cells.load(),
        distinct(),
        "a field written into one cell and read from another would show the console the wrong \
         count, and a book with no timestamp must stay without one rather than read as stale"
    );
}

#[test]
fn a_loss_is_answered_by_one_first_frame_only() {
    let feed = FeedCells::default();
    assert!(!feed.recovered(), "nothing was lost");
    feed.lost();
    assert!(
        feed.recovered(),
        "the first frame after a loss is the recovery"
    );
    assert!(!feed.recovered(), "the frames after it are not");
}

#[test]
fn a_frame_before_any_arrives_is_no_frame_at_all() {
    let feed = FeedCells::default();
    assert_eq!(feed.last_frame_at_ms(), None);
    feed.frame(64, 1_790_000_000_000, 0, &Coverage::default());
    assert_eq!(feed.last_frame_at_ms(), Some(1_790_000_000_000));
    assert_eq!((feed.frames(), feed.bytes()), (1, 64));
}
