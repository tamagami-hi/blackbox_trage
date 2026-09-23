use super::*;
use crate::dhan_api::feed_packets::Depth;
use crate::execution::boxes::BoxState;
use crate::execution::synthetic::{entry_book, thin_book};
use crate::execution::walkthrough::order;
use crate::strategy::money::{Money, format_rupees};

const DAY: &str = "2026-09-23";

fn session() -> Session {
    Session {
        day: DAY.to_owned(),
        mode: Mode::Paper,
        sequence: 0,
        timings: Vec::new(),
        backend: Vec::new(),
    }
}

async fn journal() -> (Journal, tempfile::TempDir) {
    let scratch = tempfile::tempdir().expect("a scratch directory");
    let path = scratch.path().join("execution.jsonl");
    let (journal, _) = Journal::open(path).await.expect("a new journal");
    (journal, scratch)
}

fn with_depth(quotes: [Depth; BOX_LEGS]) -> EntryOrder {
    let mut placed = order(&entry_book()).expect("the fixture prices");
    placed.proposal.legs = std::array::from_fn(|at| {
        let mut leg = placed.proposal.legs[at];
        leg.depth = quotes[at];
        leg
    });
    placed
}

#[test]
fn intent_identifiers_are_issued_in_order_and_never_repeat() {
    let mut session = session();
    let issued: Vec<String> = (0..3).map(|_| session.next_intent()).collect();
    assert_eq!(
        issued,
        vec![
            "2026-09-23-000001".to_owned(),
            "2026-09-23-000002".to_owned(),
            "2026-09-23-000003".to_owned(),
        ]
    );
}

#[tokio::test]
async fn a_book_that_fills_every_leg_establishes_the_box() {
    let (mut journal, scratch) = journal().await;
    let mut book = Book::default();
    let placed = order(&entry_book()).expect("the fixture prices");

    let (intent, outcome) = enter(&mut journal, &mut book, &mut session(), &placed)
        .await
        .expect("the entry walks");

    assert_eq!(outcome, EntryOutcome::Established);
    let held = book.get(&intent).expect("the box is on the book");
    assert_eq!(held.state, BoxState::Open);
    assert_eq!(format_rupees(held.reserved), "45000.00");
    assert!(held.position.is_some());
    drop(scratch);
}

#[tokio::test]
async fn a_partial_fill_aborts_with_residual_and_keeps_the_margin() {
    let (mut journal, scratch) = journal().await;
    let mut book = Book::default();
    let thin = thin_book();
    let placed = with_depth(std::array::from_fn(|at| thin[at].depth));

    let (intent, outcome) = enter(&mut journal, &mut book, &mut session(), &placed)
        .await
        .expect("the entry walks");

    assert_eq!(outcome, EntryOutcome::Aborted { residual: true });
    let held = book.get(&intent).expect("the box is on the book");
    assert_eq!(held.state, BoxState::NeedsIntervention);
    assert_eq!(format_rupees(held.reserved), "45000.00");
    assert_eq!(book.reservations().len(), 1);
    drop(scratch);
}

#[tokio::test]
async fn a_book_that_fills_nothing_aborts_flat_and_releases_the_margin() {
    let (mut journal, scratch) = journal().await;
    let mut book = Book::default();
    let placed = with_depth([Depth::default(); BOX_LEGS]);

    let (intent, outcome) = enter(&mut journal, &mut book, &mut session(), &placed)
        .await
        .expect("the entry walks");

    assert_eq!(outcome, EntryOutcome::Aborted { residual: false });
    let held = book.get(&intent).expect("the box is on the book");
    assert_eq!(
        held.state,
        BoxState::Aborted,
        "nothing filled, so the box is confirmed flat rather than needing intervention"
    );
    assert_eq!(held.reserved, Money::ZERO);
    assert_eq!(book.reservations().len(), 0);
    assert_eq!(book.unresolved().count(), 0);
    drop(scratch);
}

#[tokio::test]
async fn the_entry_intent_is_journalled_before_any_leg_is_dispatched() {
    let (mut journal, scratch) = journal().await;
    let mut book = Book::default();
    let placed = order(&entry_book()).expect("the fixture prices");
    let (_, _) = enter(&mut journal, &mut book, &mut session(), &placed)
        .await
        .expect("the entry walks");

    let bytes = tokio::fs::read(journal.path())
        .await
        .expect("the journal is readable");
    let outcome = crate::execution::journal::replay(&bytes).expect("it replays");
    assert!(matches!(
        outcome.records.first().map(|record| &record.event),
        Some(crate::execution::records::Event::EntryIntent(_))
    ));
    assert!(matches!(
        outcome.records.get(1).map(|record| &record.event),
        Some(crate::execution::records::Event::Dispatched(_))
    ));
    drop(scratch);
}
