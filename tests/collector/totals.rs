use super::*;

use crate::box_arbitrage::execution::journal::frame;
use crate::box_arbitrage::execution::records::{Event, Record, Settled};
use crate::box_arbitrage::execution::support::{
    INTENT, entry_legs_filled, established, exit_credit_units, exit_records, filled_debit_units,
    record,
};
use crate::box_arbitrage::strategy::box_math::ExitReason;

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
        all.paper.boxes, 1,
        "the carried copy is the same box, not a second one"
    );
    assert_eq!(all.paper.established, 1);
    assert_eq!(all.paper.settled, 1);
    let net = exit_credit_units() - filled_debit_units() - CHARGES;
    assert_eq!(
        all.paper.realised.map(|realised| realised.net),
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
            Event::EntryIntent(Box::new(crate::box_arbitrage::execution::support::entry(
                45_000,
            ))),
        ),
        record(
            3,
            Event::EntryIntent(Box::new(crate::box_arbitrage::execution::support::entry(
                45_000,
            ))),
        ),
    ];
    let damaged = of_day(&framed(&gapped));
    let good = of_day(&framed(&settled_box()));
    assert!(damaged.is_err());

    let all = fold([("2026-09-22", &damaged), ("2026-09-23", &good)]);

    assert_eq!(all.days, 2);
    assert_eq!(all.unreadable.len(), 1);
    assert!(all.unreadable[0].starts_with("2026-09-22: "));
    assert_eq!(all.paper.settled, 1);
}

#[test]
fn no_journal_at_all_realises_zero_rather_than_nothing_known() {
    let all = fold(std::iter::empty());
    assert_eq!(all.days, 0);
    assert_eq!(all.first_day, None);
    assert_eq!(
        all.paper.realised.map(|realised| realised.net),
        Some("0.00".to_owned())
    );
}

#[test]
fn realised_since_a_baseline_counts_only_what_became_final_after_it() {
    let settled = settled_box();
    let settled_at = settled.last().expect("the settlement is last").at_ms;
    let day = of_day(&framed(&settled));
    let net = Money::from_units(exit_credit_units() - filled_debit_units() - CHARGES);

    let counted = realised_since([&day], settled_at).expect("it reads");
    assert_eq!(counted.paper.realised_gains, net);
    assert_eq!(
        counted.live,
        Ledger::default(),
        "a paper box's result never reaches the live ledger"
    );
    let after = realised_since([&day], settled_at + 1).expect("it reads");
    assert_eq!(
        after.paper.realised_gains,
        Money::ZERO,
        "a budget entered after the settlement does not count it"
    );
}

#[test]
fn an_unreadable_day_makes_the_count_unknown_rather_than_zero() {
    let gapped = [
        record(
            1,
            Event::EntryIntent(Box::new(crate::box_arbitrage::execution::support::entry(
                45_000,
            ))),
        ),
        record(
            3,
            Event::EntryIntent(Box::new(crate::box_arbitrage::execution::support::entry(
                45_000,
            ))),
        ),
    ];
    let damaged = of_day(&framed(&gapped));
    let good = of_day(&framed(&settled_box()));

    assert!(realised_since([&good, &damaged], i64::MIN).is_err());
}

#[test]
fn each_day_keeps_its_own_ledger_newest_first() {
    let first = of_day(&framed(&open_box()));
    let second = of_day(&framed(&settled_box()));

    let all = fold([("2026-09-23", &first), ("2026-09-24", &second)]);

    let days: Vec<(&str, usize, &str)> = all
        .by_day
        .iter()
        .map(|row| {
            (
                row.day.as_str(),
                row.paper.settled,
                row.paper.realised.net.as_str(),
            )
        })
        .collect();
    let net = format_rupees(Money::from_units(
        exit_credit_units() - filled_debit_units() - CHARGES,
    ));
    assert_eq!(
        days,
        vec![("2026-09-24", 1, net.as_str()), ("2026-09-23", 0, "0.00")],
        "the carried box settles on the second day and only there"
    );
}

#[test]
fn a_live_day_is_totalled_apart_from_paper_and_never_mixed_into_it() {
    let mut records = settled_box();
    if let Some(Event::EntryIntent(intent)) = records.first_mut().map(|first| &mut first.event) {
        intent.mode = Mode::Live;
    }
    let day = of_day(&framed(&records));

    let all = fold([("2026-09-25", &day)]);

    let net = format_rupees(Money::from_units(
        exit_credit_units() - filled_debit_units() - CHARGES,
    ));
    assert_eq!(all.live.settled, 1);
    assert_eq!(
        all.live
            .realised
            .as_ref()
            .map(|realised| realised.net.as_str()),
        Some(net.as_str())
    );
    assert_eq!(all.paper.boxes, 0);
    assert_eq!(
        all.paper.realised.map(|realised| realised.net),
        Some("0.00".to_owned())
    );
    let row = all.by_day.first().expect("one day");
    assert_eq!(
        (row.live.settled, row.live.realised.net.as_str()),
        (1, net.as_str())
    );
    assert_eq!(
        (row.paper.settled, row.paper.realised.net.as_str()),
        (0, "0.00")
    );
}
