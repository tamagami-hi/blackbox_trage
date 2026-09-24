use super::*;

use crate::execution::journal::frame;
use crate::execution::records::{Event, Record, Settled};
use crate::execution::support::{
    INTENT, entry_legs_filled, established, exit_credit_units, exit_records, filled_debit_units,
    record,
};
use crate::strategy::box_math::ExitReason;

const CHARGES: i128 = 35_000_000;

fn framed(records: &[Record]) -> Vec<u8> {
    records
        .iter()
        .map(|entry| frame(entry).expect("a record frames"))
        .collect::<String>()
        .into_bytes()
}

fn open_box() -> Vec<Record> {
    let mut records = entry_legs_filled();
    let next = records.len() as u64 + 1;
    records.push(established(next));
    records
}

fn settled_box() -> Vec<Record> {
    let mut records = open_box();
    let length = records.len() as u64;
    records.extend(exit_records(length));
    records.push(record(
        records.len() as u64 + 1,
        Event::Settled(Settled {
            intent: INTENT.to_owned(),
            reason: ExitReason::EdgeConverged,
            exit_credit_units: exit_credit_units(),
            charges_incurred_units: CHARGES,
            realised_net_units: exit_credit_units() - filled_debit_units() - CHARGES,
        }),
    ));
    records
}

#[test]
fn a_box_carried_into_the_next_day_is_counted_once_and_realised_where_it_settled() {
    let first = of_day(&framed(&open_box()));
    let second = of_day(&framed(&settled_box()));

    let all = fold([("2026-09-23", &first), ("2026-09-24", &second)]);

    assert_eq!(all.days, 2);
    assert_eq!(all.first_day.as_deref(), Some("2026-09-23"));
    assert_eq!(
        all.boxes, 1,
        "the carried copy is the same box, not a second one"
    );
    assert_eq!(all.established, 1);
    assert_eq!(all.settled, 1);
    let net = exit_credit_units() - filled_debit_units() - CHARGES;
    assert_eq!(
        all.realised.map(|realised| realised.net),
        Some(format_rupees(Money::from_units(net))),
        "the open day realised nothing, so the total is the settling day's alone"
    );
    assert!(all.unreadable.is_empty());
}

#[test]
fn a_day_that_will_not_replay_is_named_rather_than_counted_as_nothing() {
    let gapped = [
        record(
            1,
            Event::EntryIntent(crate::execution::support::entry(45_000)),
        ),
        record(
            3,
            Event::EntryIntent(crate::execution::support::entry(45_000)),
        ),
    ];
    let damaged = of_day(&framed(&gapped));
    let good = of_day(&framed(&settled_box()));
    assert!(damaged.is_err());

    let all = fold([("2026-09-22", &damaged), ("2026-09-23", &good)]);

    assert_eq!(all.days, 2);
    assert_eq!(all.unreadable.len(), 1);
    assert!(all.unreadable[0].starts_with("2026-09-22: "));
    assert_eq!(all.settled, 1);
}

#[test]
fn no_journal_at_all_realises_zero_rather_than_nothing_known() {
    let all = fold(std::iter::empty());
    assert_eq!(all.days, 0);
    assert_eq!(all.first_day, None);
    assert_eq!(
        all.realised.map(|realised| realised.net),
        Some("0.00".to_owned())
    );
}
