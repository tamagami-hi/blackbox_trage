use super::*;

use tokio::sync::watch;

use crate::control::authority::Drain;
use crate::execution::orders::Command;
use crate::margin::admission::Reservations;
use crate::strategy::selector::ScanBand;
use crate::strategy::selector::Selector;
use crate::watcher::cycle::{latest, run};
use crate::watcher::support::{
    LOT, box_ladder, config, generous_margin_settings, idle_dispatch, nothing_exposed, planned,
    running, selected, snapshot_with, stopped_or_running, trading_midday,
};
use std::time::Duration;

#[test]
fn five_snapshots_published_before_one_evaluation_leave_no_backlog() {
    let mut watcher = Watcher::new(
        config(ScanBand::Two, true, -1_000_000),
        generous_margin_settings(),
        running(),
        nothing_exposed(),
        crate::execution::line::detached(),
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

    let outcome = watcher.evaluate_latest(&snapshot, selector.plan(), since, RunState::Running);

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
        running(),
        nothing_exposed(),
        crate::execution::line::detached(),
    );
    let base = snapshot_with(5, 500, &box_ladder);
    let selector = planned(&base, ScanBand::Two);
    let since = Instant::now();

    for sequence in 1..=3 {
        let mut next = base.clone();
        next.sequence = sequence;
        watcher.evaluate_latest(&next, selector.plan(), since, RunState::Running);
    }

    assert_eq!(watcher.stats().evaluations, 3);
    assert_eq!(watcher.stats().coalesced, 0);
}

#[test]
fn an_unconfigured_selector_still_evaluates_the_heartbeat_and_counts_the_skip() {
    let mut watcher = Watcher::new(
        config(ScanBand::Two, true, -1_000_000),
        generous_margin_settings(),
        running(),
        nothing_exposed(),
        crate::execution::line::detached(),
    );
    let base = snapshot_with(5, 500, &box_ladder);
    let since = Instant::now();

    let outcome = watcher.evaluate_latest(&base, None, since, RunState::Running);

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
        running(),
        nothing_exposed(),
        crate::execution::line::detached(),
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
        running(),
        nothing_exposed(),
        crate::execution::line::detached(),
    );
    let base = snapshot_with(7, 500, &box_ladder);
    let selector = planned(&base, ScanBand::Three);
    watcher.prime_margin_for_test(
        &base,
        selector.plan().expect("a plan"),
        crate::strategy::money::Money::from_rupees(1),
    );

    watcher.evaluate_latest(&base, selector.plan(), Instant::now(), RunState::Running);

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
        running(),
        nothing_exposed(),
        crate::execution::line::detached(),
    )
    .on_wall(trading_midday);
    let selector = planned(&base, ScanBand::Two);

    let task = tokio::spawn(run(
        receiver,
        Duration::from_millis(50),
        watcher,
        selected(&selector),
        Instant::now(),
        idle_dispatch(),
        |_, _, _, _| {},
    ));
    drop(sender);

    let ended = tokio::time::timeout(Duration::from_secs(2), task).await;
    assert!(
        ended.is_ok(),
        "closing the snapshot channel must end the watcher rather than spin on the heartbeat"
    );
}

fn funded(watcher: &mut Watcher, snapshot: &EvaluationSnapshot, selector: &Selector) {
    watcher.evaluate_latest(snapshot, selector.plan(), Instant::now(), RunState::Running);
    if let Some(plan) = selector.plan() {
        watcher.prime_margin_for_test(snapshot, plan, Money::from_rupees(40_000));
    }
}

#[test]
fn a_second_evaluation_over_the_same_snapshot_is_not_starved_by_the_first() {
    let base = snapshot_with(5, 500, &box_ladder);
    let selector = planned(&base, ScanBand::Two);
    let mut watcher = Watcher::new(
        config(ScanBand::Two, true, -1_000_000),
        generous_margin_settings(),
        running(),
        nothing_exposed(),
        crate::execution::line::detached(),
    );

    funded(&mut watcher, &base, &selector);

    let first = watcher.evaluate_latest(&base, selector.plan(), Instant::now(), RunState::Running);
    assert_eq!(
        first.proposals.len(),
        1,
        "the first pass proposes once the estimate is known"
    );
    assert!(!first.admission.entries_stopped);

    let second = watcher.evaluate_latest(&base, selector.plan(), Instant::now(), RunState::Running);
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
        running(),
        nothing_exposed(),
        crate::execution::line::detached(),
    );
    funded(&mut watcher, &base, &selector);

    for pass in 1..=20 {
        let outcome =
            watcher.evaluate_latest(&base, selector.plan(), Instant::now(), RunState::Running);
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
    let (published, committed) = watch::channel(Arc::new(holding(table)));

    let mut before = Watcher::new(
        config(ScanBand::Two, true, -1_000_000),
        generous_margin_settings(),
        running(),
        committed.clone(),
        crate::execution::line::detached(),
    );
    funded(&mut before, &base, &selector);
    let _ = before.evaluate_latest(&base, selector.plan(), Instant::now(), RunState::Running);
    assert_eq!(before.committed_margin(), Some(held));
    assert_eq!(before.stats().committed_reservations, 1);

    drop(before);

    let mut after = Watcher::new(
        config(ScanBand::Two, true, -1_000_000),
        generous_margin_settings(),
        running(),
        committed,
        crate::execution::line::detached(),
    );
    funded(&mut after, &base, &selector);
    let _ = after.evaluate_latest(&base, selector.plan(), Instant::now(), RunState::Running);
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
    let (published, committed) = watch::channel(Arc::new(holding(table)));

    let mut watcher = Watcher::new(
        config(ScanBand::Two, true, -1_000_000),
        generous_margin_settings(),
        running(),
        committed,
        crate::execution::line::detached(),
    );
    funded(&mut watcher, &base, &selector);
    let _ = watcher.evaluate_latest(&base, selector.plan(), Instant::now(), RunState::Running);
    assert_eq!(watcher.committed_margin(), Some(Money::from_rupees(45_000)));

    published.send_replace(Arc::new(holding(Reservations::default())));
    let _ = watcher.evaluate_latest(&base, selector.plan(), Instant::now(), RunState::Running);
    assert_eq!(
        watcher.committed_margin(),
        Some(Money::ZERO),
        "a settlement republishes the table and the running Watcher must pick it up"
    );
    assert_eq!(watcher.stats().committed_reservations, 0);
}

fn holding(table: Reservations) -> crate::execution::orders::Exposure {
    crate::execution::orders::Exposure {
        reservations: Arc::new(table),
        ..crate::execution::orders::Exposure::default()
    }
}

fn exposed(
    positions: Vec<crate::execution::orders::HeldPosition>,
    live: &[&str],
) -> (
    watch::Sender<Arc<crate::execution::orders::Exposure>>,
    watch::Receiver<Arc<crate::execution::orders::Exposure>>,
) {
    let exposure = crate::execution::orders::Exposure {
        live: false,
        positions,
        residual: Vec::new(),
        live_keys: live.iter().map(|key| Arc::from(*key)).collect(),
        ..crate::execution::orders::Exposure::default()
    };
    watch::channel(Arc::new(exposure))
}

fn held_at(
    snapshot: &crate::market_data::snapshot::EvaluationSnapshot,
    strike: usize,
) -> crate::execution::orders::HeldPosition {
    let slot = snapshot.underlyings[0].strikes[strike];
    let upper = snapshot.underlyings[0].strikes[strike + 1];
    crate::execution::orders::HeldPosition {
        intent: Arc::from("2026-09-23-000001"),
        position: crate::strategy::box_math::OpenBox {
            direction: crate::strategy::box_math::Direction::Long,
            width_units: 50_000_000,
            quantity: crate::strategy::money::Quantity::from_units(LOT).expect("a lot"),
            filled_debit: Money::from_rupees(1),
            gross_edge_at_entry: Money::from_rupees(1),
            expected_net_at_entry: Money::from_rupees(1),
            entry_charges_incurred: Money::ZERO,
        },
        security_ids: [
            snapshot.contracts[slot.call].security_id,
            snapshot.contracts[upper.call].security_id,
            snapshot.contracts[upper.put].security_id,
            snapshot.contracts[slot.put].security_id,
        ],
        expiry_day: None,
        stock_option: false,
        opened_at_ms: 0,
    }
}

#[test]
fn a_published_position_is_monitored_once_its_contracts_are_found() {
    let base = snapshot_with(5, 500, &box_ladder);
    let selector = planned(&base, ScanBand::Two);
    let (published, exposure) = exposed(vec![held_at(&base, 0)], &[]);

    let mut watcher = Watcher::new(
        config(ScanBand::Two, true, -1_000_000),
        generous_margin_settings(),
        running(),
        exposure,
        crate::execution::line::detached(),
    );
    funded(&mut watcher, &base, &selector);
    let _ = watcher.evaluate_latest(&base, selector.plan(), Instant::now(), RunState::Running);

    assert_eq!(
        watcher.stats().monitor.monitored,
        1,
        "the published position must resolve to snapshot indices and be monitored"
    );
    drop(published);
}

#[test]
fn a_position_whose_contracts_left_the_universe_is_not_monitored_against_the_wrong_leg() {
    let base = snapshot_with(5, 500, &box_ladder);
    let selector = planned(&base, ScanBand::Two);
    let mut stranded = held_at(&base, 0);
    stranded.security_ids = [90_001, 90_002, 90_003, 90_004];
    let (published, exposure) = exposed(vec![stranded], &[]);

    let mut watcher = Watcher::new(
        config(ScanBand::Two, true, -1_000_000),
        generous_margin_settings(),
        running(),
        exposure,
        crate::execution::line::detached(),
    );
    funded(&mut watcher, &base, &selector);
    let _ = watcher.evaluate_latest(&base, selector.plan(), Instant::now(), RunState::Running);

    assert_eq!(
        watcher.stats().monitor.monitored,
        0,
        "an unresolvable position must be dropped rather than mapped onto another contract"
    );
    drop(published);
}

#[test]
fn a_box_that_is_already_live_is_not_proposed_again() {
    let base = snapshot_with(5, 500, &box_ladder);
    let selector = planned(&base, ScanBand::Two);
    let mut watcher = Watcher::new(
        config(ScanBand::Two, true, -1_000_000),
        generous_margin_settings(),
        running(),
        nothing_exposed(),
        crate::execution::line::detached(),
    );
    funded(&mut watcher, &base, &selector);
    let first = watcher.evaluate_latest(&base, selector.plan(), Instant::now(), RunState::Running);
    let proposed = first.proposals[0].box_id();

    let (published, exposure) = exposed(Vec::new(), &[proposed.as_str()]);
    let mut aware = Watcher::new(
        config(ScanBand::Two, true, -1_000_000),
        generous_margin_settings(),
        running(),
        exposure,
        crate::execution::line::detached(),
    );
    funded(&mut aware, &base, &selector);
    let second = aware.evaluate_latest(&base, selector.plan(), Instant::now(), RunState::Running);

    assert!(
        second.proposals.is_empty(),
        "the box {proposed} is already live and must not be proposed a second time"
    );
    assert_eq!(second.duplication.already_live, 1);
    assert_eq!(
        second.reserved_this_pass,
        Money::ZERO,
        "a suppressed proposal must not consume scan headroom"
    );
    drop(published);
}

#[test]
fn a_stopped_engine_evaluates_nothing_and_leaves_no_backlog_behind_it() {
    let (authority, guard) = stopped_or_running(false);
    let mut watcher = Watcher::new(
        config(ScanBand::Two, true, -1_000_000),
        generous_margin_settings(),
        guard,
        nothing_exposed(),
        crate::execution::line::detached(),
    );
    let base = snapshot_with(5, 500, &box_ladder);
    let selector = planned(&base, ScanBand::Two);
    let since = Instant::now();

    assert_eq!(
        watcher.stance(),
        RunState::Stopped,
        "a stopped engine with nothing open must not evaluate"
    );
    for sequence in 1..=4 {
        watcher.note_stopped(sequence, RunState::Stopped);
    }
    let stats = watcher.stats();
    assert_eq!(stats.skipped_stopped, 4);
    assert_eq!(stats.evaluations, 0);
    assert_eq!(
        stats.run_state,
        RunState::Stopped,
        "the console has to be told why nothing moved"
    );

    authority.send_replace(crate::control::Authority {
        killed: false,
        running: true,
        entries_open: true,
        live_permitted: false,
    });
    assert_eq!(watcher.stance(), RunState::Running);

    let mut next = base.clone();
    next.sequence = 5;
    let outcome = watcher.evaluate_latest(&next, selector.plan(), since, RunState::Running);
    assert_eq!(outcome.snapshot_sequence, 5);
    assert_eq!(watcher.stats().evaluations, 1);
    assert_eq!(
        watcher.stats().coalesced,
        0,
        "snapshots skipped while stopped are not a backlog to blame on coalescing"
    );
    assert_eq!(
        watcher.stats().run_state,
        RunState::Running,
        "the state must clear the moment evaluation resumes"
    );
}

#[tokio::test]
async fn the_loop_proposes_nothing_until_the_engine_switch_lets_it() {
    let (authority, guard) = stopped_or_running(false);
    let mut watcher = Watcher::new(
        config(ScanBand::Two, true, -1_000_000),
        generous_margin_settings(),
        guard,
        nothing_exposed(),
        crate::execution::line::detached(),
    )
    .on_wall(trading_midday);
    let base = snapshot_with(5, 500, &box_ladder);
    let selector = planned(&base, ScanBand::Two);
    funded(&mut watcher, &base, &selector);
    let evaluated = watcher.stats().evaluations;

    let (snapshots, feed) = watch::channel(Arc::new(base.clone()));
    let (commands, mut queue) = crate::execution::line::CommandLine::new(8);
    let dispatch = crate::watcher::dispatch::Dispatch {
        commands,
        ..idle_dispatch()
    };
    let (published, mut reports) = watch::channel(WatcherStats::default());

    let loop_task = tokio::spawn(run(
        feed,
        std::time::Duration::from_millis(50),
        watcher,
        selected(&selector),
        Instant::now(),
        dispatch,
        move |_, stats, _, _| {
            published.send_replace(stats);
        },
    ));

    let mut next = base.clone();
    next.sequence = 6;
    snapshots.send_replace(Arc::new(next));
    reports.changed().await.expect("the loop publishes");
    let stopped = *reports.borrow_and_update();
    assert_eq!(stopped.skipped_stopped, 1);
    assert_eq!(stopped.evaluations, evaluated);
    assert_eq!(stopped.run_state, RunState::Stopped);
    assert_eq!(
        stopped.evaluation_us, None,
        "a stopped pass must not hand the latency rings a timing it did not take"
    );
    assert!(
        queue.try_recv().is_err(),
        "a stopped engine must not put a command on the wire"
    );

    authority.send_replace(crate::control::Authority {
        killed: false,
        running: true,
        entries_open: true,
        live_permitted: false,
    });
    let mut next = base.clone();
    next.sequence = 7;
    snapshots.send_replace(Arc::new(next));
    reports.changed().await.expect("the loop publishes again");
    let resumed = *reports.borrow_and_update();
    assert_eq!(
        resumed.evaluations,
        evaluated + 1,
        "the switch going on is all it takes to resume"
    );
    assert_eq!(resumed.run_state, RunState::Running);
    assert!(resumed.evaluation_us.is_some());
    assert!(
        queue.try_recv().is_ok(),
        "the fixture proposes, so the running loop must dispatch"
    );

    drop(snapshots);
    loop_task.await.expect("the loop ends when the feed does");
}

#[test]
fn a_draining_engine_proposes_nothing_and_keeps_signalling_exits() {
    let base = snapshot_with(5, 500, &box_ladder);
    let selector = planned(&base, ScanBand::Two);
    let (_held, exposure) = exposed(vec![held_at(&base, 0)], &[]);
    let mut watcher = Watcher::new(
        config(ScanBand::Two, true, -1_000_000),
        generous_margin_settings(),
        running(),
        exposure,
        crate::execution::line::detached(),
    );
    funded(&mut watcher, &base, &selector);

    let open = watcher.evaluate_latest(&base, selector.plan(), Instant::now(), RunState::Running);
    assert!(
        !open.proposals.is_empty(),
        "the fixture must propose while running, or this test proves nothing"
    );
    assert!(
        !open.exits.is_empty(),
        "the held box closes on its merits here, which is what the drain must not lose"
    );
    let drained_before = watcher.stats().entries_drained;

    let draining = watcher.evaluate_latest(
        &base,
        selector.plan(),
        Instant::now(),
        RunState::Draining(Drain::Halting),
    );
    assert!(
        draining.proposals.is_empty(),
        "a draining engine must not price an entry, let alone reserve for one"
    );
    assert_eq!(
        draining.reserved_this_pass,
        Money::ZERO,
        "a suppressed pass must not touch the margin headroom"
    );
    assert!(
        !draining.exits.is_empty(),
        "stop opening and keep closing is the whole of a drain"
    );
    assert_eq!(watcher.stats().entries_drained, drained_before + 1);
    assert_eq!(
        watcher.stats().run_state,
        RunState::Draining(Drain::Halting)
    );
    assert_eq!(
        watcher.stats().skipped_unconfigured,
        0,
        "a drain is not the same fact as an unconfigured profile"
    );
}

mod flight;
mod session;

fn held_since(base: &crate::market_data::snapshot::EvaluationSnapshot, held_ms: i64) -> Watcher {
    let mut young = held_at(base, 0);
    young.opened_at_ms = trading_midday() * 1_000 - held_ms;
    let (_held, exposure) = exposed(vec![young], &[]);
    let mut holding = config(ScanBand::Two, true, -1_000_000);
    holding.minimum_hold_ms = 2_000;
    let mut watcher = Watcher::new(
        holding,
        generous_margin_settings(),
        running(),
        exposure,
        crate::execution::line::detached(),
    )
    .on_wall(trading_midday);
    funded(&mut watcher, base, &planned(base, ScanBand::Two));
    watcher
}

#[test]
fn a_box_younger_than_the_minimum_hold_keeps_its_exit_until_the_hold_passes() {
    let base = snapshot_with(5, 500, &box_ladder);
    let selector = planned(&base, ScanBand::Two);

    let mut young = held_since(&base, 1_999);
    let early = young.evaluate_latest(&base, selector.plan(), Instant::now(), RunState::Running);
    assert!(
        early.exits.is_empty(),
        "a box open under two seconds must not close on its merits yet"
    );
    assert_eq!(
        (
            young.stats().exits_waiting_hold,
            young.stats().exits_deferred_by_hold
        ),
        (1, 1)
    );

    let draining = young.evaluate_latest(
        &base,
        selector.plan(),
        Instant::now(),
        RunState::Draining(Drain::Halting),
    );
    assert!(
        !draining.exits.is_empty(),
        "a drain is a safety exit and never waits out the hold"
    );

    let mut held = held_since(&base, 2_000);
    let released = held.evaluate_latest(&base, selector.plan(), Instant::now(), RunState::Running);
    assert!(
        !released.exits.is_empty(),
        "at the hold the exit goes; the fixture closes on its merits"
    );
    assert_eq!(held.stats().exits_waiting_hold, 0);
}
