use super::*;

use crate::box_arbitrage::execution::records::Aborted;
use crate::box_arbitrage::execution::records::BoxPhase;
use crate::box_arbitrage::execution::support::{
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
    assert!(first[0].text.starts_with("trade · "));
    assert!(first[0].text.contains("\npaper box"));
    assert!(first[0].text.contains("aborted flat"));
    assert!(first[0].text.contains("error: every leg was rejected"));

    assert!(
        pending(&records, &book, 3, 0).is_empty(),
        "a cursor past it says it was sent"
    );
}

#[test]
fn intents_and_fills_are_not_announcements_but_an_opened_box_is() {
    let mut records = entry_legs_filled();
    let book = Book::replay(&records).expect("replays");
    assert!(pending(&records, &book, 0, 0).is_empty());

    let next = records.len() as u64 + 1;
    records.push(established(next));
    let book = Book::replay(&records).expect("replays");
    let opened = pending(&records, &book, 0, 0);
    assert_eq!(opened.len(), 1, "one notice per box, never one per leg");
    assert_eq!(opened[0].seq, next);
    assert!(opened[0].text.contains(" opened\n"), "{}", opened[0].text);
    assert!(opened[0].text.contains("expected net: "));
}

#[test]
fn a_batch_moves_the_cursor_to_its_last_notice_and_stays_inside_one_message() {
    let notice = |seq: u64, size: usize| Notice {
        seq,
        text: "n".repeat(size),
    };
    let batched = batches(vec![
        notice(4, 100),
        notice(7, 100),
        notice(9, compose::MAX_MESSAGE_CHARS - 150),
        notice(12, 10),
    ]);
    let summary: Vec<(u64, u64)> = batched
        .iter()
        .map(|(batch, count)| (batch.seq, *count))
        .collect();
    assert_eq!(summary, vec![(7, 2), (12, 2)]);
    for (batch, _) in &batched {
        assert!(compose::length(&batch.text) <= compose::MAX_MESSAGE_CHARS);
    }
}

#[test]
fn a_record_carried_from_an_earlier_day_is_not_announced_again() {
    let records = aborted_journal();
    let book = Book::replay(&records).expect("replays");
    let after_them = records.last().expect("records").at_ms + 1;

    assert!(pending(&records, &book, 0, after_them).is_empty());
}

#[test]
fn a_live_box_is_marked_live_and_a_missed_one_says_it_is_being_unwound() {
    let mut records = entry_legs_filled();
    if let Some(Event::EntryIntent(intent)) = records.first_mut().map(|first| &mut first.event) {
        intent.mode = crate::box_arbitrage::execution::records::Mode::Live;
    }
    let book = Book::replay(&records).expect("replays");
    let filled: [u32; 4] =
        std::array::from_fn(|at| book.get(INTENT).expect("on the book").legs[at].filled_units);
    let next = records.len() as u64 + 1;
    records.push(record(
        next,
        Event::Aborted(Aborted {
            intent: INTENT.to_owned(),
            detail: format!("{MISSED} the fills give an expected net of 90.00, below the gate"),
            residual_units: filled,
            charges_units: 0,
        }),
    ));
    let book = Book::replay(&records).expect("replays");

    let notice = pending(&records, &book, 0, 0);
    assert_eq!(notice.len(), 1);
    let text = &notice[0].text;
    assert!(text.contains("\nLIVE box"), "{text}");
    assert!(text.contains("missed after fill"), "{text}");
    assert!(text.contains("unwound at market at once"), "{text}");
    assert!(
        !text.contains("partial residual"),
        "a missed box holds all four legs, not a partial residual: {text}"
    );
}
