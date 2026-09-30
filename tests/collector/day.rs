use super::*;

use crate::box_arbitrage::execution::journal::frame;
use crate::box_arbitrage::execution::records::{Event, Record};
use crate::box_arbitrage::execution::support::{entry, entry_legs_filled, record};

fn framed(records: &[Record]) -> Vec<u8> {
    records
        .iter()
        .map(|entry| frame(entry).expect("a record frames"))
        .collect::<String>()
        .into_bytes()
}

#[test]
fn a_torn_tail_is_reported_and_the_complete_records_still_read() {
    let mut bytes = framed(&entry_legs_filled());
    bytes.extend_from_slice(b"0000abcd {\"v\":1,\"seq\":");

    let day = assemble("2026-09-23", Some(&bytes), None);

    assert!(day.torn_tail.is_some());
    assert_eq!(day.damage, None);
    assert_eq!(day.cycles.len(), 1);
    assert_eq!(day.cycles[0].state, "establishing");
}

#[test]
fn a_journal_with_a_gap_shows_its_damage_instead_of_an_empty_day() {
    let records = [
        record(1, Event::EntryIntent(Box::new(entry(45_000)))),
        record(3, Event::EntryIntent(Box::new(entry(45_000)))),
    ];

    let day = assemble("2026-09-23", Some(&framed(&records)), None);

    assert!(day.cycles.is_empty());
    assert!(
        day.damage
            .as_deref()
            .is_some_and(|text| text.contains("will not replay")),
        "an unreadable day must not look like a day with no trades"
    );
}

#[test]
fn a_journal_the_book_refuses_is_named_as_such() {
    let mut records = entry_legs_filled();
    records.remove(0);
    for (at, entry) in records.iter_mut().enumerate() {
        entry.seq = at as u64 + 1;
    }

    let day = assemble("2026-09-23", Some(&framed(&records)), None);

    assert!(day.cycles.is_empty());
    assert!(
        day.damage
            .as_deref()
            .is_some_and(|text| text.contains("does not reduce"))
    );
}

#[test]
fn no_journal_is_an_empty_day_with_no_damage() {
    let day = assemble("2026-09-23", None, None);
    assert!(day.cycles.is_empty());
    assert_eq!(day.damage, None);
    assert_eq!(day.journal_records, 0);
}

#[test]
fn a_postback_is_matched_to_its_box_and_leg_through_the_journal() {
    use crate::box_arbitrage::execution::records::{BoxPhase, correlation};
    use crate::box_arbitrage::execution::support::INTENT;

    let records = entry_legs_filled();
    let id = correlation(INTENT, BoxPhase::Entry, 0, 1);
    let body = serde_json::json!({ "orderId": "9", "correlationId": id }).to_string();
    let postbacks = crate::box_arbitrage::execution::postback::line(&body, None, 1);

    let day = assemble(
        "2026-09-23",
        Some(&framed(&records)),
        Some(postbacks.as_bytes()),
    );

    let row = &day.postbacks.rows[0];
    assert_eq!(row.box_intent.as_deref(), Some(INTENT));
    assert_eq!(row.leg.as_deref(), Some("entry K2 CE"));

    let unknown = assemble("2026-09-23", None, Some(postbacks.as_bytes()));
    assert_eq!(
        unknown.postbacks.rows[0].box_intent, None,
        "a correlation the journal never dispatched is not guessed from its text"
    );
}
