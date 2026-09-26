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
        record(1, Event::EntryIntent(entry(45_000))),
        record(3, Event::EntryIntent(entry(45_000))),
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
