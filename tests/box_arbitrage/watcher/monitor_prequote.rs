use super::*;
use crate::box_arbitrage::margin::poll::{QuotedLeg, QuotedLegs};
use crate::dhan::feed_packets::Depth;

const OPENED_MS: i64 = 1_790_000_000_000;
const LEAD_MS: i64 = 1_400;

#[test]
fn quote_tracking_without_depth_waits_for_its_own_quote_and_ignores_retained_depth() {
    let snapshot = snapshot_with(5, 500, &box_ladder);
    let held = held(&snapshot, 0);
    let settings = config(ScanBand::Two, true, 1_200);
    let empty = QuotedLegs::new();
    let tracking = |quoted| Prequote {
        quoted,
        lead_ms: 0,
        now_ms: OPENED_MS + 3_000,
    };
    let waiting = monitor_quoted(
        &snapshot,
        std::slice::from_ref(&held),
        (&settings.exit, &settings.per_unit, &DHAN_NSE_OPTIONS),
        DrainScope::Nothing,
        tracking(&empty),
    );
    assert!(waiting.signals.is_empty());
    assert_eq!(waiting.marks[0].book, MarkBook::Quote);
    assert!(matches!(waiting.marks[0].mark, Mark::Unpriced(_)));

    let mut no_feed = snapshot.clone();
    for contract in &mut no_feed.contracts {
        contract.book_live = false;
    }
    let quoted = quoted_at(&snapshot, &held, OPENED_MS + 2_500);
    let decided = monitor_quoted(
        &no_feed,
        std::slice::from_ref(&held),
        (&settings.exit, &settings.per_unit, &DHAN_NSE_OPTIONS),
        DrainScope::Nothing,
        tracking(&quoted),
    );
    assert_eq!(decided.signals.len(), 1);
    assert_eq!(decided.marks[0].book, MarkBook::Quote);
}

fn quoted_at(snapshot: &EvaluationSnapshot, held: &MonitoredBox, at_ms: i64) -> QuotedLegs {
    held.security_ids
        .iter()
        .zip(held.legs)
        .map(|(id, at)| {
            let depth = snapshot.contracts[at].depth;
            (*id, QuotedLeg { depth, at_ms })
        })
        .collect()
}

fn run(
    snapshot: &EvaluationSnapshot,
    held: &MonitoredBox,
    quoted: &QuotedLegs,
    (now_ms, scope): (i64, DrainScope),
) -> MonitorOutcome {
    let settings = config(ScanBand::Two, true, 1_200);
    monitor_quoted(
        snapshot,
        std::slice::from_ref(held),
        (&settings.exit, &settings.per_unit, &DHAN_NSE_OPTIONS),
        scope,
        Prequote {
            quoted,
            lead_ms: LEAD_MS,
            now_ms,
        },
    )
}

#[test]
fn past_the_hold_a_merit_exit_waits_for_a_quote_taken_after_the_pre_quote_point() {
    let snapshot = snapshot_with(5, 500, &box_ladder);
    let held = held(&snapshot, 0);
    let past_hold = (OPENED_MS + 2_500, DrainScope::Nothing);

    let unquoted = run(&snapshot, &held, &QuotedLegs::new(), past_hold);
    assert!(unquoted.signals.is_empty(), "the feed's exit is not taken");
    assert_eq!(unquoted.counts.awaiting_prequote, 1);

    let early = quoted_at(&snapshot, &held, OPENED_MS + LEAD_MS - 1);
    let too_early = run(&snapshot, &held, &early, past_hold);
    assert!(
        too_early.signals.is_empty(),
        "a quote before 70% of the hold is too old"
    );
    assert_eq!(too_early.counts.awaiting_prequote, 1);

    let prequote = quoted_at(&snapshot, &held, OPENED_MS + LEAD_MS);
    let decided = run(&snapshot, &held, &prequote, past_hold);
    assert_eq!(decided.signals.len(), 1);
    assert_eq!(decided.counts.awaiting_prequote, 0);
    assert_eq!(decided.marks[0].book, MarkBook::Quote);
    assert_eq!(decided.marks[0].book_age_us, Some(1_100_000));
}

#[test]
fn an_exit_the_feed_shows_but_the_pre_quote_cannot_close_is_not_signalled() {
    let snapshot = snapshot_with(5, 500, &box_ladder);
    let held = held(&snapshot, 0);
    let mut quoted = quoted_at(&snapshot, &held, OPENED_MS + LEAD_MS);
    if let Some(leg) = quoted.get_mut(&held.security_ids[1]) {
        leg.depth = Depth::default();
    }

    let outcome = run(
        &snapshot,
        &held,
        &quoted,
        (OPENED_MS + 2_500, DrainScope::Nothing),
    );

    assert!(outcome.signals.is_empty());
    assert_eq!(outcome.counts.unpriced, 1, "Dhan's book cannot close it");
}

#[test]
fn the_signal_carries_dhans_quoted_books_rather_than_the_feeds() {
    let snapshot = snapshot_with(5, 500, &box_ladder);
    let held = held(&snapshot, 0);
    let mut quoted = quoted_at(&snapshot, &held, OPENED_MS + LEAD_MS);
    let moved = quoted.get_mut(&held.security_ids[0]).expect("a leg");
    moved.depth[0].bid.quantity += 1;
    let expected = moved.depth;

    let outcome = run(
        &snapshot,
        &held,
        &quoted,
        (OPENED_MS + 2_500, DrainScope::Nothing),
    );

    assert_eq!(outcome.signals[0].quotes[0], expected);
}

#[test]
fn only_a_forced_exit_goes_without_dhans_quote() {
    let snapshot = snapshot_with(5, 500, &box_ladder);
    let held = held(&snapshot, 0);
    let none = QuotedLegs::new();

    let drained = run(
        &snapshot,
        &held,
        &none,
        (OPENED_MS + 2_500, DrainScope::Everything),
    );
    assert_eq!(drained.signals.len(), 1);
    assert_eq!(drained.counts.awaiting_prequote, 0);

    let inside = run(
        &snapshot,
        &held,
        &none,
        (OPENED_MS + 1_000, DrainScope::Nothing),
    );
    assert!(
        inside.signals.is_empty(),
        "a merit exit is decided on Dhan's quote alone, never on the 5-level feed"
    );
    assert_eq!(inside.counts.awaiting_prequote, 1);
}

#[test]
fn a_manual_exit_is_decided_on_dhans_quote_and_waits_for_one() {
    let snapshot = snapshot_with(5, 500, &box_ladder);
    let mut held = held(&snapshot, 0);
    held.requested = true;

    let waiting = run(
        &snapshot,
        &held,
        &QuotedLegs::new(),
        (OPENED_MS + 2_500, DrainScope::Nothing),
    );
    assert!(
        waiting.signals.is_empty(),
        "no manual exit leaves on the feed's book"
    );
    assert_eq!(waiting.counts.awaiting_prequote, 1);

    let quoted = quoted_at(&snapshot, &held, OPENED_MS + LEAD_MS);
    let sent = run(
        &snapshot,
        &held,
        &quoted,
        (OPENED_MS + 2_500, DrainScope::Nothing),
    );
    assert_eq!(sent.signals.len(), 1);
    assert_eq!(sent.marks[0].book, MarkBook::Quote);
}
