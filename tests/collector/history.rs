use super::*;

use crate::box_arbitrage::execution::records::Aborted;
use crate::box_arbitrage::execution::support::{
    INTENT, dispatched, entry, entry_legs_filled, established, exit_records, record,
};

fn closing_journal() -> Vec<Record> {
    let mut records = entry_legs_filled();
    let next = records.len() as u64 + 1;
    records.push(established(next));
    let length = records.len() as u64;
    records.extend(exit_records(length));
    records
}

fn only(records: &[Record]) -> Cycle {
    let book = Book::replay(records).expect("the journal replays");
    let mut all = cycles(records, &book);
    assert_eq!(all.len(), 1);
    all.remove(0)
}

#[test]
fn a_box_mid_exit_reads_as_closing_with_every_leg_accounted_for() {
    let records = closing_journal();
    let cycle = only(&records);

    assert_eq!(cycle.state, "closing");
    assert_eq!(
        cycle.closed_at_ms, None,
        "the book stamps the establishment as resolved; that is not a close"
    );
    assert_eq!(cycle.exit_reason, Some("EDGE_CONVERGED"));
    assert_eq!(
        cycle.realised_net, None,
        "nothing is realised until a settlement is journaled"
    );
    assert_eq!(cycle.steps.len(), records.len());
    assert!(
        cycle.steps.windows(2).all(|pair| pair[0].seq < pair[1].seq),
        "the timeline is in journal order"
    );

    let entries: Vec<&Order> = cycle.orders.iter().filter(|o| o.phase == "entry").collect();
    let exits: Vec<&Order> = cycle.orders.iter().filter(|o| o.phase == "exit").collect();
    assert_eq!(entries.len(), 4);
    assert_eq!(exits.len(), 4);
    assert_eq!(entries[0].average_price.as_deref(), Some("351.00"));
    assert_eq!(entries[0].broker_ref.as_deref(), Some("broker-0"));
    assert_eq!(entries[0].status, "filled");
    assert!(entries.iter().all(|leg| leg.correlation.is_some()));
}

#[test]
fn an_abort_with_nothing_filled_is_aborted_and_realises_nothing() {
    let records = vec![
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
    ];
    let cycle = only(&records);

    assert_eq!(cycle.state, "aborted");
    assert_eq!(cycle.closed_at_ms, Some(records[2].at_ms));
    assert_eq!(cycle.realised_net, None);
    assert!(
        cycle.steps[2]
            .detail
            .starts_with("aborted: every leg was rejected")
    );
    assert!(
        cycle.orders.iter().all(|leg| leg.average_price.is_none()),
        "an unfilled leg has no average to show, not a zero"
    );
}

#[test]
fn a_record_for_another_box_stays_out_of_this_timeline() {
    let mut records = closing_journal();
    let mut foreign = entry(45_000);
    foreign.intent = "2026-09-23-000099".to_owned();
    foreign.box_key = "OTHER".to_owned();
    let next = records.len() as u64 + 1;
    records.push(record(next, Event::EntryIntent(Box::new(foreign))));

    let book = Book::replay(&records).expect("the journal replays");
    let all = cycles(&records, &book);

    assert_eq!(all.len(), 2);
    assert_eq!(all[0].steps.len(), records.len() - 1);
    assert_eq!(all[1].steps.len(), 1);
    assert_eq!(all[1].state, "establishing");
}

#[test]
fn a_settled_box_names_its_fees_and_when_it_was_established() {
    let mut records = closing_journal();
    let charges = 35_000_000;
    records.push(record(
        records.len() as u64 + 1,
        Event::Settled(crate::box_arbitrage::execution::records::Settled {
            intent: INTENT.to_owned(),
            reason: crate::box_arbitrage::strategy::box_math::ExitReason::EdgeConverged,
            exit_credit_units: crate::box_arbitrage::execution::support::exit_credit_units(),
            charges_incurred_units: charges,
            realised_net_units: crate::box_arbitrage::execution::support::exit_credit_units()
                - crate::box_arbitrage::execution::support::filled_debit_units()
                - charges,
        }),
    ));
    let cycle = only(&records);

    let established_at = records
        .iter()
        .find(|step| matches!(step.event, Event::Established(_)))
        .map(|step| step.at_ms);
    assert_eq!(cycle.established_at_ms, established_at);
    assert_eq!(cycle.entry_charges.as_deref(), Some("150.00"));
    assert_eq!(
        cycle.exit_charges.as_deref(),
        Some("200.00"),
        "exit fees are the settlement's total charges less the entry's"
    );
    assert!(cycle.closed_at_ms > cycle.established_at_ms);
}

#[test]
fn a_box_still_establishing_has_no_fees_to_state() {
    let records = entry_legs_filled();
    let cycle = only(&records);

    assert_eq!(cycle.established_at_ms, None);
    assert_eq!(cycle.entry_charges, None);
    assert_eq!(cycle.exit_charges, None);
}
