use super::*;
use crate::dhan_api::orders::reply::{Stated, Status};
use crate::dhan_api::orders::updates::{OrderUpdate, Source};

const ORDER: &str = "112111182198";

fn update(source: Source, status: Status, filled: u32, average: Option<i64>) -> OrderUpdate {
    OrderUpdate {
        source,
        order_id: ORDER.to_owned(),
        correlation: Some("2026-09-23-000001-e0".to_owned()),
        stated: Stated::Known(status),
        quantity_units: Some(100),
        filled_units: Some(filled),
        average_price_units: average,
        reason_code: None,
        reason: None,
    }
}

fn read(status: Status, filled: u32, average: i64) -> OrderUpdate {
    update(Source::Read, status, filled, Some(average))
}

#[test]
fn partial_fills_derive_each_rise_at_the_price_the_averages_imply() {
    let mut trail = Trail::default();

    let first = trail.observe(&read(Status::PartTraded, 60, 35_100_000));
    assert_eq!(
        first.fill,
        Some(DerivedFill {
            fill_id: format!("{ORDER}:60"),
            quantity_units: 60,
            price_units: 35_100_000,
        })
    );
    assert_eq!(first.ended, None);

    let second = trail.observe(&read(Status::Traded, 100, 35_112_000));
    let fill = second.fill.expect("the rise to 100 is a fill");
    assert_eq!(fill.fill_id, format!("{ORDER}:100"));
    assert_eq!(fill.quantity_units, 40);
    assert_eq!(
        fill.price_units, 35_130_000,
        "(351.12 x 100 - 351.00 x 60) / 40 is 351.30"
    );
    assert_eq!(second.ended, Some(Status::Traded));
    assert_eq!(second.conflict, None);
}

#[test]
fn a_rise_whose_price_is_not_whole_rounds_to_the_nearest_price_unit() {
    let mut trail = Trail::default();
    trail.observe(&read(Status::PartTraded, 3, 10_000_000));
    let fill = trail
        .observe(&read(Status::PartTraded, 10, 10_000_001))
        .fill
        .expect("a rise");
    assert_eq!(
        fill.price_units, 10_000_001,
        "(10000001 x 10 - 10000000 x 3) / 7 is 10000001.43, one price unit is a thousandth of a paise"
    );
}

#[test]
fn a_duplicate_state_from_the_racing_source_derives_nothing() {
    let mut trail = Trail::default();
    let first = trail.observe(&update(Source::Postback, Status::PartTraded, 0, None));
    assert_eq!(first, Observation::default());
    trail.observe(&read(Status::PartTraded, 60, 35_100_000));

    let again = trail.observe(&read(Status::PartTraded, 60, 35_100_000));
    assert_eq!(
        again,
        Observation::default(),
        "the same state twice is one fill"
    );
    let racing = trail.observe(&update(Source::Postback, Status::PartTraded, 60, None));
    assert_eq!(
        racing,
        Observation::default(),
        "the postback that lost the race brings nothing new"
    );
}

#[test]
fn an_older_state_arriving_late_from_another_source_is_ignored_not_a_conflict() {
    let mut trail = Trail::default();
    trail.observe(&read(Status::PartTraded, 60, 35_100_000));

    let late = trail.observe(&update(Source::Postback, Status::PartTraded, 30, None));
    assert_eq!(late, Observation::default());

    let next = trail.observe(&read(Status::Traded, 100, 35_112_000));
    assert!(
        next.fill.is_some(),
        "derivation carries on after a stale update"
    );
    assert_eq!(next.conflict, None);
}

#[test]
fn a_push_that_arrives_out_of_order_is_stale_and_the_read_prices_the_fill() {
    let mut trail = Trail::default();
    let traded = trail.observe(&update(Source::Postback, Status::Traded, 100, None));
    assert!(
        traded.unpriced,
        "Dhan's postback carries no average, so the fill waits for a read"
    );
    let late = trail.observe(&update(Source::Postback, Status::Pending, 0, None));
    assert_eq!(
        late,
        Observation::default(),
        "Dhan sent PENDING after TRADED for the same order within one second on 2026-09-25; \
         that is an older state arriving late, not the broker taking a fill back"
    );

    let read = trail.observe(&read(Status::Traded, 100, 980_000));
    assert_eq!(read.conflict, None);
    assert_eq!(read.fill.map(|fill| fill.quantity_units), Some(100));
    assert_eq!(read.ended, Some(Status::Traded));
}

#[test]
fn a_read_whose_own_quantity_moves_backwards_is_still_a_conflict() {
    let mut trail = Trail::default();
    trail.observe(&read(Status::PartTraded, 60, 35_000_000));
    let backwards = trail.observe(&read(Status::PartTraded, 40, 35_000_000));
    assert!(
        backwards
            .conflict
            .is_some_and(|detail| detail.contains("back to 40")),
        "the broker's own book taking a fill back is not a delivery race"
    );
}

#[test]
fn the_same_quantity_at_a_different_average_is_a_conflict() {
    let mut trail = Trail::default();
    trail.observe(&read(Status::PartTraded, 60, 35_100_000));
    let differing = trail.observe(&update(
        Source::Postback,
        Status::PartTraded,
        60,
        Some(35_105_000),
    ));
    assert!(differing.conflict.is_some());
}

#[test]
fn more_filled_than_ordered_is_a_conflict() {
    let mut trail = Trail::default();
    let over = trail.observe(&read(Status::Traded, 101, 35_100_000));
    assert!(over.conflict.is_some());
    assert_eq!(over.fill, None);
}

#[test]
fn a_postback_rise_waits_for_a_priced_source_and_the_end_waits_with_it() {
    let mut trail = Trail::default();
    let ahead = trail.observe(&update(Source::Postback, Status::Cancelled, 40, None));
    assert!(
        ahead.unpriced,
        "a rise with no average needs a read to price it"
    );
    assert_eq!(ahead.fill, None);
    assert_eq!(
        ahead.ended, None,
        "a leg is not ended while part of what it filled is unpriced"
    );

    let priced = trail.observe(&read(Status::Cancelled, 40, 35_100_000));
    assert_eq!(priced.fill.map(|fill| fill.quantity_units), Some(40));
    assert_eq!(priced.ended, Some(Status::Cancelled));
    assert!(!priced.unpriced);

    let repeat = trail.observe(&read(Status::Cancelled, 40, 35_100_000));
    assert_eq!(repeat.ended, None, "an end is reported once");
}

#[test]
fn an_order_cannot_end_twice_in_different_ways() {
    let mut trail = Trail::default();
    trail.observe(&read(Status::Rejected, 0, 0));
    let contradicting = trail.observe(&read(Status::Cancelled, 0, 0));
    assert!(contradicting.conflict.is_some());
}

#[test]
fn a_rejection_with_nothing_filled_ends_at_once() {
    let mut trail = Trail::default();
    let rejected = trail.observe(&update(Source::Postback, Status::Rejected, 0, None));
    assert_eq!(rejected.ended, Some(Status::Rejected));
    assert!(!rejected.unpriced);
}
