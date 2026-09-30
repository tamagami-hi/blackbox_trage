use super::*;

use crate::box_arbitrage::execution::records::EntryIntent;
use crate::box_arbitrage::execution::support::{
    entry, entry_legs_filled, established, exit_records, record,
};

const FIXTURE_DAY: &str = "2026-09-21";

fn closing_journal() -> Vec<Record> {
    let mut records = entry_legs_filled();
    let next = records.len() as u64 + 1;
    records.push(established(next));
    let length = records.len() as u64;
    records.extend(exit_records(length));
    records
}

fn projected(day: &str, records: &[Record]) -> Result<Projection> {
    let book = Book::replay(records).expect("the journal replays");
    project(day, records, &book)
}

#[test]
fn a_box_mid_exit_projects_its_box_its_orders_its_fills_and_every_event() {
    let records = closing_journal();
    let rows = projected(FIXTURE_DAY, &records).expect("it projects");

    assert_eq!(rows.boxes.len(), 1);
    assert_eq!(rows.boxes[0].state, "closing");
    assert_eq!(rows.boxes[0].closed_at_ms, None);
    assert_eq!(rows.boxes[0].trading_day, "2026-09-23");
    assert_eq!(rows.orders.len(), 8, "four entry legs and four exit legs");
    assert_eq!(rows.fills.len(), 8);
    assert_eq!(rows.events.len(), records.len());
    assert_eq!(rows.boxes[0].margin_units, 4_500_000_000);
}

#[test]
fn every_attempt_projects_its_own_order_rows_keyed_by_its_attempt() {
    let records = crate::box_arbitrage::execution::support::twice_unwound();
    let rows = projected(FIXTURE_DAY, &records).expect("it projects");

    let unwinds: Vec<(i32, i16)> = rows
        .orders
        .iter()
        .filter(|row| row.phase == "unwind")
        .map(|row| (row.attempt, row.leg))
        .collect();
    assert_eq!(
        unwinds,
        vec![(2, 0), (1, 0)],
        "the finished attempt's leg is kept beside the working one"
    );
    assert!(
        rows.orders
            .iter()
            .filter(|row| row.phase == "entry")
            .all(|row| row.attempt == 0)
    );
}

#[test]
fn records_carried_from_an_earlier_day_are_not_projected_twice() {
    let records = closing_journal();
    let rows = projected("2026-09-22", &records).expect("it projects");

    assert_eq!(
        rows.boxes.len(),
        1,
        "the box is still upserted under its intent"
    );
    assert_eq!(rows.orders.len(), 8);
    assert!(
        rows.events.is_empty() && rows.fills.is_empty(),
        "copies carried into a later journal were already projected from their own day"
    );
}

#[test]
fn money_that_does_not_fit_a_bigint_is_refused_not_truncated() {
    let huge: EntryIntent = EntryIntent {
        expected_net_units: i128::from(i64::MAX) + 1,
        ..entry(45_000)
    };
    let records = vec![record(
        1,
        crate::box_arbitrage::execution::records::Event::EntryIntent(Box::new(huge)),
    )];

    let refused = projected(FIXTURE_DAY, &records).expect_err("an overflow is refused");

    assert!(refused.to_string().contains("expected net"));
}
