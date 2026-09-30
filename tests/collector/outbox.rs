use super::*;

use crate::box_arbitrage::execution::records::Aborted;
use crate::box_arbitrage::execution::records::BoxPhase;
use crate::box_arbitrage::execution::support::{
    INTENT, dispatched, entry, entry_legs_filled, established, record,
};

fn aborted_journal() -> Vec<Record> {
    vec![
        record(1, Event::EntryIntent(Box::new(entry(45_000)))),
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
    let text = &first[0].text;
    assert!(text.starts_with("💹 <b>TRADE</b> · "), "{text}");
    assert!(text.contains("\n<b>Paper box"), "{text}");
    assert!(text.contains("aborted flat"), "{text}");
    assert!(
        text.contains("<blockquote expandable>every leg was rejected"),
        "{text}"
    );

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
    assert!(
        opened[0].text.contains(" opened</b>\n"),
        "{}",
        opened[0].text
    );
    assert!(
        opened[0].text.contains("• Expected net: <b>₹"),
        "{}",
        opened[0].text
    );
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
    assert!(text.contains("\n<b>LIVE box"), "{text}");
    assert!(text.contains("missed after fill"), "{text}");
    assert!(text.contains("unwound at once, at limits"), "{text}");
    assert!(
        !text.contains("partial residual"),
        "a missed box holds all four legs, not a partial residual: {text}"
    );
}

fn unwound(seq: u64, attempt: u32, residual_units: [u32; 4]) -> Record {
    record(
        seq,
        Event::Unwound(crate::box_arbitrage::execution::records::Unwound {
            intent: INTENT.to_owned(),
            attempt,
            offset_units: [0; 4],
            residual_units,
            credit_units: 0,
            charges_units: 4_000,
            realised_net_units: residual_units
                .iter()
                .all(|units| *units == 0)
                .then_some(-12_000),
        }),
    )
}

#[test]
fn a_residual_still_held_after_its_fifth_unwind_attempt_alerts_once() {
    let records: Vec<Record> = (1..=7)
        .map(|attempt| unwound(u64::from(attempt), attempt, [0, 75, 0, 0]))
        .collect();

    let notices = pending(&records, &Book::default(), 0, 0);

    assert_eq!(notices.len(), 1, "one alert, none at the 4th or the 6th");
    assert_eq!(notices[0].seq, u64::from(DEAD_UNWIND_ATTEMPT));
    let text = &notices[0].text;
    assert!(
        text.contains("still holds a residual after 5 unwind attempts"),
        "{text}"
    );
    assert!(
        text.contains("• Residual per leg: <b>0 · 75 · 0 · 0</b>"),
        "{text}"
    );
    assert!(text.contains("never stops unwinding"), "{text}");
}

#[test]
fn an_unwind_that_ends_flat_on_its_fifth_attempt_is_news_not_an_alert() {
    let records = vec![unwound(5, DEAD_UNWIND_ATTEMPT, [0; 4])];

    let notices = pending(&records, &Book::default(), 0, 0);

    assert_eq!(notices.len(), 1);
    assert!(
        notices[0].text.contains("unwound flat"),
        "{}",
        notices[0].text
    );
    assert!(
        !notices[0].text.contains("still holds"),
        "{}",
        notices[0].text
    );
}
