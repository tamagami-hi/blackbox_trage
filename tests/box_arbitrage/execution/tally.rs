use super::*;
use crate::box_arbitrage::execution::records::{Event, Record, Settled};
use crate::box_arbitrage::execution::support::{
    INTENT, entry_legs_filled, established, exit_credit_units, exit_records, filled_debit_units,
    record,
};
use crate::box_arbitrage::strategy::box_math::ExitReason;
use crate::common::money::Money;

const CHARGES: i128 = 35_000_000;

fn settled_in(mode: Mode) -> Vec<Record> {
    let mut records = entry_legs_filled();
    if let Some(Event::EntryIntent(intent)) = records.first_mut().map(|first| &mut first.event) {
        intent.mode = mode;
    }
    records.push(established(records.len() as u64 + 1));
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

fn net() -> Money {
    Money::from_units(exit_credit_units() - filled_debit_units() - CHARGES)
}

#[test]
fn a_live_box_and_its_money_are_counted_under_live_alone() {
    let book = Book::replay(&settled_in(Mode::Live)).expect("the journal reduces");

    let tallies = tallies_of(&book);

    assert_eq!(tallies.live.sent, 1);
    assert_eq!(tallies.live.established, 1);
    assert_eq!(tallies.live.settled, 1);
    assert_eq!(
        tallies.live.realised.map(|ledger| ledger.realised_gains),
        Some(net())
    );
    assert_eq!(
        tallies.paper,
        ModeTally {
            realised: Some(Ledger::default()),
            ..ModeTally::default()
        },
        "a live result never shows as paper"
    );
}

#[test]
fn a_paper_box_never_reaches_the_live_tally() {
    let book = Book::replay(&settled_in(Mode::Paper)).expect("the journal reduces");

    let tallies = tallies_of(&book);

    assert_eq!(tallies.paper.settled, 1);
    assert_eq!(
        tallies.paper.realised.map(|ledger| ledger.realised_gains),
        Some(net())
    );
    assert_eq!(tallies.live.sent, 0);
    assert_eq!(
        tallies.live.realised.map(|ledger| ledger.realised_gains),
        Some(Money::ZERO)
    );
}

#[test]
fn a_box_still_working_counts_as_open_in_its_own_mode() {
    let mut records = settled_in(Mode::Live);
    records.truncate(entry_legs_filled().len());
    let book = Book::replay(&records).expect("the journal reduces");

    let tallies = tallies_of(&book);

    assert_eq!(tallies.live.open, 1);
    assert_eq!(tallies.live.settled, 0);
    assert_eq!(tallies.paper.open, 0);
}
