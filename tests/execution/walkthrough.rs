use super::*;
use crate::execution::journal::replay;
use crate::execution::walkthrough::unwind_the_residual;
use crate::strategy::box_math::ExitReason;
use crate::strategy::money::{Money, format_rupees};

const EXPECTED_RECORDS: usize = 71;
// These moved by exactly 47.00 when STT went from 0.10% to the Finance Act 2026
// rate of 0.15%: the same fills, the same prices, forty-seven rupees less profit.
// That is the whole reason an unverified rate card is a correctness problem and
// not a documentation one.
const SETTLED_REALISED: &str = "1676.01";
const SETTLED_CHARGES: &str = "403.99";

struct Walked {
    book: Book,
    settled: String,
    aborted: String,
    path: std::path::PathBuf,
    scratch: tempfile::TempDir,
}

async fn walk() -> Walked {
    let scratch = tempfile::tempdir().expect("a scratch directory");
    let path = scratch.path().join("execution-walkthrough.jsonl");
    let (mut journal, opened) = Journal::open(path.clone()).await.expect("a new journal");
    assert!(opened.records.is_empty());

    let mut book = Book::default();
    let mut session = session();
    let settled = establish(&mut journal, &mut book, &mut session)
        .await
        .expect("the entry walks");
    assert!(
        settle(&mut journal, &mut book, &settled, &mut session)
            .await
            .expect("the exit walks"),
        "the walkthrough box did not settle"
    );
    let aborted = abort(&mut journal, &mut book, &mut session)
        .await
        .expect("the thin box aborts");
    assert!(
        unwind_the_residual(&mut journal, &mut book, &aborted, &mut session)
            .await
            .expect("the unwind walks"),
        "the unwind did not flatten the residual"
    );

    Walked {
        book,
        settled,
        aborted,
        path,
        scratch,
    }
}

#[tokio::test]
async fn the_walkthrough_settles_the_first_box_on_the_numbers_it_reports() {
    let walked = walk().await;
    let held = walked
        .book
        .get(&walked.settled)
        .expect("the first box is on the book");

    assert_eq!(held.state, BoxState::Closed);
    assert_eq!(held.reserved, Money::ZERO);
    assert_eq!(held.entry.mode, Mode::Paper);
    assert_eq!(held.entry.margin_basis, MarginBasis::Estimated);

    let settled = held.settled.as_ref().expect("the settlement is recorded");
    assert_eq!(settled.reason, ExitReason::EdgeConverged);
    assert_eq!(
        format_rupees(Money::from_units(settled.realised_net_units)),
        SETTLED_REALISED
    );
    assert_eq!(
        format_rupees(Money::from_units(settled.charges_incurred_units)),
        SETTLED_CHARGES
    );

    let ledger = walked.book.realised();
    assert_eq!(
        format_rupees(ledger.realised_gains),
        SETTLED_REALISED,
        "the settled box is the only gain; the unwound one is a loss"
    );
    drop(walked.scratch);
}

#[tokio::test]
async fn the_two_boxes_take_separate_intent_identifiers() {
    let walked = walk().await;
    assert_ne!(walked.settled, walked.aborted);
    assert!(walked.settled.ends_with("000001"));
    assert!(walked.aborted.ends_with("000002"));
    drop(walked.scratch);
}

#[tokio::test]
async fn the_aborted_box_is_unwound_flat_and_gives_its_margin_back() {
    let walked = walk().await;
    let held = walked
        .book
        .get(&walked.aborted)
        .expect("the second box is on the book");

    assert_eq!(held.state, BoxState::Unwound);
    let filled: Vec<u32> = held.legs.iter().map(|leg| leg.filled_units).collect();
    assert_eq!(filled, vec![100, 30, 100, 100]);
    assert_eq!(held.residual_units(), [0, 0, 0, 0]);
    assert_eq!(held.reserved, Money::ZERO);

    assert_eq!(walked.book.reservations().len(), 0);
    assert_eq!(
        walked
            .book
            .reservations()
            .committed_total()
            .map(format_rupees)
            .as_deref(),
        Some("0.00"),
        "nothing is held once the residual is flat"
    );
    assert_eq!(walked.book.open().count(), 0);
    assert_eq!(walked.book.unresolved().count(), 0);
    assert!(
        walked.book.realised().realised_losses > Money::ZERO,
        "unwinding a half-filled box at the touch costs money and must be recorded"
    );
    drop(walked.scratch);
}

#[tokio::test]
async fn the_journal_the_walkthrough_wrote_replays_into_the_same_book() {
    let walked = walk().await;
    let bytes = tokio::fs::read(&walked.path)
        .await
        .expect("the journal is readable");
    let outcome = replay(&bytes).expect("the journal replays");

    assert_eq!(outcome.records.len(), EXPECTED_RECORDS);
    assert!(outcome.torn_tail.is_none());
    assert_eq!(outcome.accepted_bytes, bytes.len() as u64);

    let rebuilt = Book::replay(&outcome.records).expect("the replayed records reduce");
    assert!(
        walked.book.matches(&rebuilt),
        "the replayed book differs from the one built as the records were written"
    );
    drop(walked.scratch);
}

#[tokio::test]
async fn cutting_the_tail_of_that_journal_loses_one_record_and_says_so() {
    let walked = walk().await;
    let mut bytes = tokio::fs::read(&walked.path)
        .await
        .expect("the journal is readable");
    let whole = bytes.len();
    bytes.truncate(whole - 12);

    let outcome = replay(&bytes).expect("a cut tail does not fail the file");
    assert_eq!(outcome.records.len(), EXPECTED_RECORDS - 1);
    assert!(outcome.torn_tail.is_some());
    drop(walked.scratch);
}
