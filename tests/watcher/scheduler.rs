use super::*;

use tokio::sync::watch;

use crate::strategy::selector::ScanBand;
use crate::watcher::support::{
    box_ladder, config, generous_margin_settings, planned, snapshot_with,
};

#[test]
fn five_snapshots_published_before_one_evaluation_leave_no_backlog() {
    let mut watcher = Watcher::new(
        config(ScanBand::Two, true, -1_000_000),
        generous_margin_settings(),
        crate::margin::admission::detached(),
    );
    let base = snapshot_with(5, 500, &box_ladder);
    let selector = planned(&base, ScanBand::Two);
    let since = Instant::now();

    let (sender, mut receiver) = watch::channel(Arc::new(base.clone()));
    for sequence in 2..=5 {
        let mut next = base.clone();
        next.sequence = sequence;
        sender.send_replace(Arc::new(next));
    }

    let snapshot = latest(&mut receiver);
    assert_eq!(
        snapshot.sequence, 5,
        "the latest-value channel keeps only the newest capture"
    );

    let outcome = watcher.evaluate_latest(&snapshot, selector.plan(), since, false);

    assert_eq!(outcome.snapshot_sequence, 5);
    assert_eq!(watcher.stats().evaluations, 1);
    assert_eq!(
        watcher.stats().coalesced,
        4,
        "four superseded captures are counted, not queued"
    );
}

#[test]
fn consecutive_snapshots_coalesce_nothing() {
    let mut watcher = Watcher::new(
        config(ScanBand::Two, true, -1_000_000),
        generous_margin_settings(),
        crate::margin::admission::detached(),
    );
    let base = snapshot_with(5, 500, &box_ladder);
    let selector = planned(&base, ScanBand::Two);
    let since = Instant::now();

    for sequence in 1..=3 {
        let mut next = base.clone();
        next.sequence = sequence;
        watcher.evaluate_latest(&next, selector.plan(), since, false);
    }

    assert_eq!(watcher.stats().evaluations, 3);
    assert_eq!(watcher.stats().coalesced, 0);
}

#[test]
fn an_unconfigured_selector_still_evaluates_the_heartbeat_and_counts_the_skip() {
    let mut watcher = Watcher::new(
        config(ScanBand::Two, true, -1_000_000),
        generous_margin_settings(),
        crate::margin::admission::detached(),
    );
    let base = snapshot_with(5, 500, &box_ladder);
    let since = Instant::now();

    let outcome = watcher.evaluate_latest(&base, None, since, false);

    assert!(outcome.proposals.is_empty());
    assert_eq!(watcher.stats().skipped_unconfigured, 1);
    assert_eq!(
        watcher.stats().evaluations,
        1,
        "position monitoring still runs when there is no scan plan"
    );
}

#[test]
fn a_heartbeat_is_counted_apart_from_an_update_driven_evaluation() {
    let mut watcher = Watcher::new(
        config(ScanBand::Two, true, -1_000_000),
        generous_margin_settings(),
        crate::margin::admission::detached(),
    );
    watcher.note_heartbeat();
    watcher.note_heartbeat();
    assert_eq!(watcher.stats().heartbeats, 2);
    assert_eq!(watcher.stats().evaluations, 0);
}

#[test]
fn the_scan_duration_is_measured_on_every_evaluation() {
    let mut watcher = Watcher::new(
        config(ScanBand::Three, true, -1_000_000),
        generous_margin_settings(),
        crate::margin::admission::detached(),
    );
    let base = snapshot_with(7, 500, &box_ladder);
    let selector = planned(&base, ScanBand::Three);

    watcher.evaluate_latest(&base, selector.plan(), Instant::now(), false);

    assert!(
        watcher.stats().last_scan_us < 200_000,
        "a seven strike scan must not take two hundred milliseconds"
    );
    assert!(watcher.stats().depth.evaluated > 0);
}

#[tokio::test]
async fn the_loop_ends_when_the_publisher_goes_away() {
    let base = snapshot_with(5, 500, &box_ladder);
    let (sender, receiver) = watch::channel(Arc::new(base.clone()));
    let watcher = Watcher::new(
        config(ScanBand::Two, true, -1_000_000),
        generous_margin_settings(),
        crate::margin::admission::detached(),
    );
    let selector = planned(&base, ScanBand::Two);

    let task = tokio::spawn(run(
        receiver,
        Duration::from_millis(50),
        watcher,
        selector,
        Instant::now(),
        |_, _, _, _, _| {},
    ));
    drop(sender);

    let ended = tokio::time::timeout(Duration::from_secs(2), task).await;
    assert!(
        ended.is_ok(),
        "closing the snapshot channel must end the watcher rather than spin on the heartbeat"
    );
}

fn funded(watcher: &mut Watcher, snapshot: &EvaluationSnapshot, selector: &Selector) {
    watcher.evaluate_latest(snapshot, selector.plan(), Instant::now(), false);
    watcher.prime_margin_for_test(Money::from_rupees(40_000));
}

#[test]
fn a_second_evaluation_over_the_same_snapshot_is_not_starved_by_the_first() {
    let base = snapshot_with(5, 500, &box_ladder);
    let selector = planned(&base, ScanBand::Two);
    let mut watcher = Watcher::new(
        config(ScanBand::Two, true, -1_000_000),
        generous_margin_settings(),
        crate::margin::admission::detached(),
    );

    funded(&mut watcher, &base, &selector);

    let first = watcher.evaluate_latest(&base, selector.plan(), Instant::now(), false);
    assert_eq!(
        first.proposals.len(),
        1,
        "the first pass proposes once the estimate is known"
    );
    assert!(!first.admission.entries_stopped);

    let second = watcher.evaluate_latest(&base, selector.plan(), Instant::now(), false);
    assert_eq!(
        second.proposals.len(),
        1,
        "the second pass must propose again; a scan reservation is not a held position"
    );
    assert!(
        !second.admission.entries_stopped,
        "entries_stopped must not latch across evaluations"
    );
    assert_eq!(
        second.reserved_this_pass, first.reserved_this_pass,
        "each pass reserves from the same headroom, not from what the last pass spent"
    );
    assert_eq!(
        watcher.committed_margin(),
        Some(Money::ZERO),
        "nothing is committed to the durable ledger until a position exists"
    );
}

#[test]
fn twenty_evaluations_leave_the_committed_ledger_untouched() {
    let base = snapshot_with(5, 500, &box_ladder);
    let selector = planned(&base, ScanBand::Two);
    let mut watcher = Watcher::new(
        config(ScanBand::Two, true, -1_000_000),
        generous_margin_settings(),
        crate::margin::admission::detached(),
    );
    funded(&mut watcher, &base, &selector);

    for pass in 1..=20 {
        let outcome = watcher.evaluate_latest(&base, selector.plan(), Instant::now(), false);
        assert_eq!(
            outcome.proposals.len(),
            1,
            "pass {pass} must still be able to propose"
        );
    }

    assert_eq!(watcher.committed_margin(), Some(Money::ZERO));
    assert_eq!(watcher.stats().committed_reservations, 0);
}

#[test]
fn a_reconnect_cannot_free_margin_the_journal_still_holds() {
    let base = snapshot_with(5, 500, &box_ladder);
    let selector = planned(&base, ScanBand::Two);
    let held = Money::from_rupees(45_000);
    let mut table = Reservations::default();
    table.reserve("2026-09-23-000001", held);
    let (published, committed) = watch::channel(Arc::new(table));

    let mut before = Watcher::new(
        config(ScanBand::Two, true, -1_000_000),
        generous_margin_settings(),
        committed.clone(),
    );
    funded(&mut before, &base, &selector);
    let _ = before.evaluate_latest(&base, selector.plan(), Instant::now(), false);
    assert_eq!(before.committed_margin(), Some(held));
    assert_eq!(before.stats().committed_reservations, 1);

    drop(before);

    let mut after = Watcher::new(
        config(ScanBand::Two, true, -1_000_000),
        generous_margin_settings(),
        committed,
    );
    funded(&mut after, &base, &selector);
    let _ = after.evaluate_latest(&base, selector.plan(), Instant::now(), false);
    assert_eq!(
        after.committed_margin(),
        Some(held),
        "a fresh Watcher after a feed reconnect must still see the committed margin"
    );
    assert_eq!(after.stats().committed_reservations, 1);
    drop(published);
}

#[test]
fn a_margin_release_reaches_the_watcher_without_rebuilding_it() {
    let base = snapshot_with(5, 500, &box_ladder);
    let selector = planned(&base, ScanBand::Two);
    let mut table = Reservations::default();
    table.reserve("2026-09-23-000001", Money::from_rupees(45_000));
    let (published, committed) = watch::channel(Arc::new(table));

    let mut watcher = Watcher::new(
        config(ScanBand::Two, true, -1_000_000),
        generous_margin_settings(),
        committed,
    );
    funded(&mut watcher, &base, &selector);
    let _ = watcher.evaluate_latest(&base, selector.plan(), Instant::now(), false);
    assert_eq!(watcher.committed_margin(), Some(Money::from_rupees(45_000)));

    published.send_replace(Arc::new(Reservations::default()));
    let _ = watcher.evaluate_latest(&base, selector.plan(), Instant::now(), false);
    assert_eq!(
        watcher.committed_margin(),
        Some(Money::ZERO),
        "a settlement republishes the table and the running Watcher must pick it up"
    );
    assert_eq!(watcher.stats().committed_reservations, 0);
}
