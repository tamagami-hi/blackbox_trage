use super::*;
use crate::execution::journal::frame;
use crate::execution::records::{BoxPhase, Event, Record};
use crate::execution::support::{INTENT, dispatched, entry, fill, record};
use crate::strategy::money::{Money, format_rupees};

const DAY: &str = "2026-09-23";

fn journal_for(records: &[Record]) -> String {
    records
        .iter()
        .map(|record| frame(record).expect("the record encodes"))
        .collect()
}

async fn recover_from(bytes: Option<&str>) -> (tempfile::TempDir, Holdings, Recovery) {
    let scratch = tempfile::tempdir().expect("a scratch directory");
    let path = scratch.path().join(format!("execution-{DAY}.jsonl"));
    if let Some(bytes) = bytes {
        tokio::fs::write(&path, bytes)
            .await
            .expect("the journal lands");
    }
    let (holdings, recovery) = Holdings::recover(DAY, &path)
        .await
        .expect("the journal recovers");
    assert_eq!(
        holdings.subscribe().borrow().committed_total(),
        recovery.committed,
        "the published table and the reported total must agree"
    );
    (scratch, holdings, recovery)
}

#[tokio::test]
async fn an_absent_journal_recovers_to_nothing_held() {
    let (scratch, holdings, recovery) = recover_from(None).await;

    assert_eq!(recovery.records, 0);
    assert_eq!(recovery.day, DAY);
    assert!(recovery.torn_tail.is_none());
    assert!(recovery.open.is_empty());
    assert!(recovery.unresolved.is_empty());
    assert_eq!(recovery.committed, Some(Money::ZERO));
    assert_eq!(holdings.subscribe().borrow().len(), 0);
    drop(scratch);
}

#[tokio::test]
async fn a_dispatched_box_recovers_with_its_margin_still_committed() {
    let records = vec![
        record(1, Event::EntryIntent(entry(45_000))),
        record(2, dispatched(0, BoxPhase::Entry)),
        record(3, fill(0, BoxPhase::Entry, 0, 351, 40)),
    ];
    let (scratch, holdings, recovery) = recover_from(Some(&journal_for(&records))).await;

    assert_eq!(recovery.records, 3);
    assert!(recovery.open.is_empty());
    assert_eq!(recovery.unresolved.len(), 1);
    assert_eq!(
        recovery.committed.map(format_rupees).as_deref(),
        Some("45000.00")
    );
    assert_eq!(holdings.subscribe().borrow().len(), 1);

    let held = &recovery.unresolved[0];
    assert_eq!(held.intent, INTENT);
    assert_eq!(held.state, "establishing");
    assert_eq!(held.filled_units, [40, 0, 0, 0]);
    assert_eq!(held.requested_units, 100);
    assert!(recovery.describe().contains("45000.00"));
    drop(scratch);
}

#[tokio::test]
async fn a_torn_tail_is_reported_rather_than_hidden() {
    let records = vec![
        record(1, Event::EntryIntent(entry(45_000))),
        record(2, dispatched(0, BoxPhase::Entry)),
    ];
    let mut bytes = journal_for(&records);
    bytes.truncate(bytes.len() - 30);
    let (scratch, _holdings, recovery) = recover_from(Some(&bytes)).await;

    assert_eq!(recovery.records, 1);
    assert!(recovery.torn_tail.is_some());
    assert!(recovery.discarded_bytes > 0);
    assert_eq!(
        recovery.committed,
        Some(Money::ZERO),
        "the dispatch that reserved the margin was the record that was lost"
    );
    drop(scratch);
}

#[tokio::test]
async fn a_journal_that_will_not_reduce_refuses_to_recover() {
    let scratch = tempfile::tempdir().expect("a scratch directory");
    let path = scratch.path().join(format!("execution-{DAY}.jsonl"));
    let records = vec![record(1, dispatched(0, BoxPhase::Entry))];
    tokio::fs::write(&path, journal_for(&records))
        .await
        .expect("the journal lands");

    let error = Holdings::recover(DAY, &path)
        .await
        .expect_err("a dispatch without an intent cannot reduce");
    assert!(error.to_string().contains("does not reduce"));
    drop(scratch);
}

#[tokio::test]
async fn the_published_table_survives_the_holdings_being_read_repeatedly() {
    let records = vec![
        record(1, Event::EntryIntent(entry(45_000))),
        record(2, dispatched(0, BoxPhase::Entry)),
    ];
    let (scratch, holdings, _recovery) = recover_from(Some(&journal_for(&records))).await;

    let first = holdings.subscribe();
    let second = holdings.subscribe();
    assert_eq!(
        first.borrow().committed_total(),
        second.borrow().committed_total()
    );
    assert_eq!(
        first
            .borrow()
            .committed_total()
            .map(format_rupees)
            .as_deref(),
        Some("45000.00")
    );
    drop(scratch);
}
