use super::*;

use crate::execution::records::Aborted;
use crate::execution::records::BoxPhase;
use crate::execution::support::{
    INTENT, dispatched, entry, entry_legs_filled, established, record,
};

fn aborted_journal() -> Vec<Record> {
    vec![
        record(1, Event::EntryIntent(entry(45_000))),
        record(2, dispatched(0, BoxPhase::Entry)),
        record(
            3,
            Event::Aborted(Aborted {
                intent: INTENT.to_owned(),
                detail: "every leg was rejected".to_owned(),
                residual_units: [0; 4],
                charges_units: 0,
            }),
        ),
    ]
}

#[test]
fn an_outcome_is_announced_once_and_only_after_the_cursor() {
    let records = aborted_journal();
    let book = Book::replay(&records).expect("replays");

    let first = pending(&records, &book, 0, 0);
    assert_eq!(first.len(), 1);
    assert_eq!(first[0].seq, 3);
    assert!(first[0].text.starts_with("paper box"));
    assert!(first[0].text.contains("aborted: every leg was rejected"));

    assert!(
        pending(&records, &book, 3, 0).is_empty(),
        "a cursor past it says it was sent"
    );
}

#[test]
fn intents_and_fills_are_not_announcements() {
    let mut records = entry_legs_filled();
    let next = records.len() as u64 + 1;
    records.push(established(next));
    let book = Book::replay(&records).expect("replays");

    assert!(pending(&records, &book, 0, 0).is_empty());
}

#[test]
fn a_record_carried_from_an_earlier_day_is_not_announced_again() {
    let records = aborted_journal();
    let book = Book::replay(&records).expect("replays");
    let after_them = records.last().expect("records").at_ms + 1;

    assert!(pending(&records, &book, 0, after_them).is_empty());
}
