use super::*;
use crate::box_arbitrage::execution::records::{Aborted, BoxPhase, Event};
use crate::box_arbitrage::execution::support::{
    INTENT, dispatched, entry, entry_legs_filled, established, record,
};

fn aborted_elsewhere(seq: u64) -> Vec<Record> {
    let mut other = entry(45_000);
    other.intent = "2026-09-23-000002".to_owned();
    other.box_key = "OTHER".to_owned();
    vec![
        record(seq, Event::EntryIntent(Box::new(other))),
        record(
            seq + 1,
            Event::Aborted(Aborted {
                intent: "2026-09-23-000002".to_owned(),
                detail: "every leg was rejected".to_owned(),
                residual_units: [0; 4],
                charges_units: 0,
            }),
        ),
    ]
}

#[test]
fn an_open_box_carries_every_record_and_a_finished_one_carries_none() {
    let mut records = entry_legs_filled();
    let next = records.len() as u64 + 1;
    records.push(established(next));
    let opened = records.len();
    records.extend(aborted_elsewhere(next + 1));

    let carried = unfinished(&records).expect("the day reduces");

    assert_eq!(carried.len(), opened);
    assert!(carried.iter().all(|kept| kept.event.intent() == INTENT));
}

#[test]
fn a_copy_interrupted_part_way_resumes_where_it_stopped() {
    let carried = entry_legs_filled();
    let written = carried[..4].to_vec();

    let rest = missing(carried.clone(), &written);

    assert_eq!(rest.len(), carried.len() - 4);
    assert_eq!(rest[0], carried[4]);
    assert!(missing(carried.clone(), &carried).is_empty());
}

#[test]
fn a_day_that_will_not_reduce_cannot_say_what_to_carry() {
    let records = vec![record(1, dispatched(0, BoxPhase::Entry))];
    assert!(unfinished(&records).is_err());
}
