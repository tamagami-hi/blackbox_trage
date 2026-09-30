use super::*;
use crate::box_arbitrage::execution::boxes::{BoxState, Refusal};
use crate::box_arbitrage::execution::records::{
    Acknowledged, BoxPhase, Cancelled, ExitIntent, Intervention, Record,
};
use crate::box_arbitrage::execution::support::{
    INTENT, QUANTITY, dispatched, entry, entry_legs_filled, established, exit_credit_units,
    exit_records, fill, filled_debit_units, leg_intent, record, stranded, unwind_legs,
};
use crate::box_arbitrage::strategy::box_math::ExitReason;
use crate::common::depth::Side;
use crate::common::money::Money;
use crate::control::profiles::OrderType;

const MARGIN: i128 = 4_500_000_000;

fn opened() -> Book {
    let mut records = entry_legs_filled();
    let next = records.len() as u64 + 1;
    records.push(established(next));
    Book::replay(&records).expect("the entry replays")
}

fn closing() -> Book {
    let mut records = entry_legs_filled();
    let next = records.len() as u64 + 1;
    records.push(established(next));
    let length = records.len() as u64;
    records.extend(exit_records(length));
    Book::replay(&records).expect("the exit replays")
}

#[test]
fn a_durable_intent_alone_holds_no_margin() {
    let book = Book::replay(&[record(1, Event::EntryIntent(Box::new(entry(45_000))))])
        .expect("it replays");
    let held = book.get(INTENT).expect("the box is on the book");
    assert_eq!(held.state, BoxState::Establishing);
    assert_eq!(held.reserved, Money::ZERO);
    assert_eq!(book.reservations().len(), 0);
}

#[test]
fn margin_is_reserved_at_the_first_dispatch_and_not_before() {
    let records = vec![
        record(1, Event::EntryIntent(Box::new(entry(45_000)))),
        record(2, dispatched(0, BoxPhase::Entry)),
    ];
    let book = Book::replay(&records).expect("it replays");
    let held = book.get(INTENT).expect("the box is on the book");
    assert_eq!(held.reserved.units(), MARGIN);
    assert_eq!(book.reservations().len(), 1);
    assert_eq!(
        book.reservations().committed_total(),
        Some(Money::from_units(MARGIN))
    );
}

#[test]
fn an_established_box_still_holds_its_margin() {
    let book = opened();
    let held = book.get(INTENT).expect("the box is on the book");
    assert_eq!(held.state, BoxState::Open);
    assert_eq!(held.reserved.units(), MARGIN);
    assert_eq!(book.open().count(), 1);
}

#[test]
fn only_a_settlement_releases_the_margin() {
    let mut records = entry_legs_filled();
    let next = records.len() as u64 + 1;
    records.push(established(next));
    let length = records.len() as u64;
    records.extend(exit_records(length));
    let mut book = Book::replay(&records).expect("the exit replays");
    assert_eq!(book.reservations().len(), 1);

    let settle = record(
        records.len() as u64 + 1,
        Event::Settled(Settled {
            intent: INTENT.to_owned(),
            reason: ExitReason::EdgeConverged,
            exit_credit_units: exit_credit_units(),
            charges_incurred_units: 35_000_000,
            realised_net_units: exit_credit_units() - filled_debit_units() - 35_000_000,
        }),
    );
    book.apply(&settle).expect("the settlement lands");

    let held = book.get(INTENT).expect("the box is on the book");
    assert_eq!(held.state, BoxState::Closed);
    assert_eq!(held.reserved, Money::ZERO);
    assert_eq!(book.reservations().len(), 0);
    assert_eq!(book.reservations().committed_total(), Some(Money::ZERO));
    assert_eq!(
        book.realised().realised_gains.units(),
        exit_credit_units() - filled_debit_units() - 35_000_000
    );
}

#[test]
fn a_cancel_an_acknowledgement_and_an_intervention_all_leave_the_margin_held() {
    let mut book = closing();
    let events = [
        Event::Cancelled(Cancelled {
            intent: INTENT.to_owned(),
            phase: BoxPhase::Exit,
            leg: 0,
        }),
        Event::Acknowledged(Acknowledged {
            intent: INTENT.to_owned(),
            phase: BoxPhase::Exit,
            leg: 1,
            broker_ref: "broker-late".to_owned(),
        }),
        Event::Intervention(Intervention {
            intent: INTENT.to_owned(),
            detail: "the postback never arrived".to_owned(),
            exit_charges_units: 0,
        }),
    ];
    for (at, event) in events.into_iter().enumerate() {
        book.apply(&record(900 + at as u64, event))
            .expect("the event lands");
        assert_eq!(book.reservations().len(), 1);
        assert_eq!(
            book.reservations().committed_total(),
            Some(Money::from_units(MARGIN))
        );
    }
    let held = book.get(INTENT).expect("the box is on the book");
    assert_eq!(held.state, BoxState::NeedsIntervention);
    assert_eq!(held.reserved.units(), MARGIN);
    assert_eq!(
        book.realised(),
        crate::box_arbitrage::margin::budget::Ledger::default()
    );
}

#[test]
fn a_settlement_whose_arithmetic_does_not_match_the_fills_is_refused() {
    let mut book = closing();
    let wrong = record(
        999,
        Event::Settled(Settled {
            intent: INTENT.to_owned(),
            reason: ExitReason::EdgeConverged,
            exit_credit_units: exit_credit_units() + 1,
            charges_incurred_units: 35_000_000,
            realised_net_units: 0,
        }),
    );
    let refusal = book.apply(&wrong).expect_err("the credit is checked");
    assert!(matches!(refusal, Refusal::Inconsistent { .. }));
    assert_eq!(
        book.get(INTENT).map(|held| held.state),
        Some(BoxState::Closing)
    );
}

#[test]
fn a_settlement_with_a_miscomputed_realised_net_is_refused() {
    let mut book = closing();
    let wrong = record(
        999,
        Event::Settled(Settled {
            intent: INTENT.to_owned(),
            reason: ExitReason::EdgeConverged,
            exit_credit_units: exit_credit_units(),
            charges_incurred_units: 35_000_000,
            realised_net_units: 1,
        }),
    );
    assert!(matches!(
        book.apply(&wrong),
        Err(Refusal::Inconsistent { .. })
    ));
}

#[test]
fn an_establishment_whose_debit_does_not_match_the_fills_is_refused() {
    let mut records = entry_legs_filled();
    let next = records.len() as u64 + 1;
    records.push(record(
        next,
        Event::Established(Established {
            intent: INTENT.to_owned(),
            filled_debit_units: filled_debit_units() + 100,
            entry_charges_units: 15_000_000,
            gross_edge_units: 200_000_000,
            expected_net_units: 125_000_000,
        }),
    ));
    let refusal = Book::replay(&records).expect_err("the debit is checked");
    assert!(matches!(refusal, Refusal::Inconsistent { .. }));
}

#[test]
fn an_establishment_with_an_unfilled_leg_is_refused() {
    let mut records = vec![record(1, Event::EntryIntent(Box::new(entry(45_000))))];
    records.push(record(2, dispatched(0, BoxPhase::Entry)));
    records.push(record(3, fill(0, BoxPhase::Entry, 0, 351, QUANTITY)));
    records.push(established(4));
    assert!(matches!(
        Book::replay(&records),
        Err(Refusal::Inconsistent { .. })
    ));
}

#[test]
fn an_abort_with_no_confirmed_fills_releases_the_margin() {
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
    let book = Book::replay(&records).expect("the abort replays");
    let held = book.get(INTENT).expect("the box is on the book");
    assert_eq!(held.state, BoxState::Aborted);
    assert_eq!(held.reserved, Money::ZERO);
    assert_eq!(book.reservations().len(), 0);
    assert_eq!(book.unresolved().count(), 0);
}

#[test]
fn an_abort_with_confirmed_fills_holds_the_margin_and_needs_intervention() {
    let records = vec![
        record(1, Event::EntryIntent(Box::new(entry(45_000)))),
        record(2, dispatched(0, BoxPhase::Entry)),
        record(3, fill(0, BoxPhase::Entry, 0, 351, 40)),
        record(
            4,
            Event::Aborted(Aborted {
                intent: INTENT.to_owned(),
                detail: "one leg filled and the rest did not".to_owned(),
                residual_units: [40, 0, 0, 0],
                charges_units: 2_000_000,
            }),
        ),
    ];
    let book = Book::replay(&records).expect("the abort replays");
    let held = book.get(INTENT).expect("the box is on the book");
    assert_eq!(held.state, BoxState::NeedsIntervention);
    assert_eq!(held.reserved.units(), MARGIN);
    assert_eq!(book.reservations().len(), 1);
    assert_eq!(book.unresolved().count(), 1);
    assert_eq!(book.open().count(), 0);
}

#[test]
fn an_abort_that_understates_its_residual_is_refused() {
    let records = vec![
        record(1, Event::EntryIntent(Box::new(entry(45_000)))),
        record(2, dispatched(0, BoxPhase::Entry)),
        record(3, fill(0, BoxPhase::Entry, 0, 351, 40)),
        record(
            4,
            Event::Aborted(Aborted {
                intent: INTENT.to_owned(),
                detail: "nothing filled, honestly".to_owned(),
                residual_units: [0; 4],
                charges_units: 0,
            }),
        ),
    ];
    assert!(matches!(
        Book::replay(&records),
        Err(Refusal::ResidualMismatch { .. })
    ));
}

#[test]
fn an_event_for_an_unknown_intent_is_refused() {
    let mut book = Book::default();
    assert!(matches!(
        book.apply(&record(1, dispatched(0, BoxPhase::Entry))),
        Err(Refusal::UnknownIntent(_))
    ));
}

#[test]
fn the_same_intent_cannot_be_opened_twice() {
    let records = vec![
        record(1, Event::EntryIntent(Box::new(entry(45_000)))),
        record(2, Event::EntryIntent(Box::new(entry(45_000)))),
    ];
    assert!(matches!(
        Book::replay(&records),
        Err(Refusal::DuplicateIntent(_))
    ));
}

#[test]
fn an_exit_intent_against_a_box_that_is_not_open_is_refused() {
    let mut book =
        Book::replay(&[record(1, Event::EntryIntent(Box::new(entry(45_000))))]).expect("replays");
    let exit = exit_records(1).remove(0);
    assert!(matches!(book.apply(&exit), Err(Refusal::WrongState { .. })));
}

#[test]
fn a_replay_rebuilds_the_same_reservations_and_ledger() {
    let mut records = entry_legs_filled();
    let next = records.len() as u64 + 1;
    records.push(established(next));
    let length = records.len() as u64;
    records.extend(exit_records(length));
    records.push(record(
        records.len() as u64 + 1,
        Event::Settled(Settled {
            intent: INTENT.to_owned(),
            reason: ExitReason::ProfitCapture,
            exit_credit_units: exit_credit_units(),
            charges_incurred_units: 35_000_000,
            realised_net_units: exit_credit_units() - filled_debit_units() - 35_000_000,
        }),
    ));

    let first = Book::replay(&records).expect("the first pass replays");
    let second = Book::replay(&records).expect("the second pass replays");
    assert_eq!(
        first.reservations().committed_total(),
        second.reservations().committed_total()
    );
    assert_eq!(first.realised(), second.realised());
    assert_eq!(
        first.get(INTENT).map(|held| held.state),
        Some(BoxState::Closed)
    );
}

#[test]
fn an_unwind_must_reverse_the_side_it_was_opened_on() {
    let mut book = stranded();
    let wrong = record(
        5,
        Event::UnwindIntent(crate::box_arbitrage::execution::records::UnwindIntent {
            intent: INTENT.to_owned(),
            attempt: 1,
            legs: [
                leg_intent(0, Side::Buy, 340, 40),
                leg_intent(1, Side::Buy, 110, 0),
                leg_intent(2, Side::Sell, 320, 0),
                leg_intent(3, Side::Buy, 115, 0),
            ],
            reference_credit_units: 0,
        }),
    );
    assert!(matches!(
        book.apply(&wrong),
        Err(Refusal::Inconsistent { .. })
    ));
}

#[test]
fn an_unwind_cannot_offset_more_than_the_residual() {
    let mut book = stranded();
    let wrong = record(
        5,
        Event::UnwindIntent(crate::box_arbitrage::execution::records::UnwindIntent {
            intent: INTENT.to_owned(),
            attempt: 1,
            legs: unwind_legs([60, 0, 0, 0]),
            reference_credit_units: 0,
        }),
    );
    assert!(matches!(
        book.apply(&wrong),
        Err(Refusal::Inconsistent { .. })
    ));
}

#[test]
fn an_unwind_to_flat_releases_the_margin_and_records_the_loss() {
    let mut book = stranded();
    let mut seq = 5;
    for event in [
        Event::UnwindIntent(crate::box_arbitrage::execution::records::UnwindIntent {
            intent: INTENT.to_owned(),
            attempt: 1,
            legs: unwind_legs([40, 0, 0, 0]),
            reference_credit_units: 0,
        }),
        dispatched(0, BoxPhase::Unwind),
        fill(0, BoxPhase::Unwind, 0, 340, 40),
    ] {
        book.apply(&record(seq, event)).expect("the unwind lands");
        seq += 1;
    }

    let credit = i128::from(340 * 100_000) * 40;
    let debit = i128::from(351 * 100_000) * 40;
    let realised = credit - debit - 2_000_000 - 500_000;
    book.apply(&record(
        seq,
        Event::Unwound(crate::box_arbitrage::execution::records::Unwound {
            intent: INTENT.to_owned(),
            attempt: 1,
            offset_units: [40, 0, 0, 0],
            residual_units: [0; 4],
            credit_units: credit,
            charges_units: 500_000,
            realised_net_units: Some(realised),
        }),
    ))
    .expect("the unwind settles");

    let held = book.get(INTENT).expect("the box is on the book");
    assert_eq!(held.state, BoxState::Unwound);
    assert_eq!(held.reserved, Money::ZERO);
    assert_eq!(held.residual_units(), [0; 4]);
    assert_eq!(book.reservations().len(), 0);
    assert_eq!(book.unresolved().count(), 0);
    assert_eq!(book.realised().realised_losses.units(), -realised);
}

#[test]
fn a_partial_unwind_keeps_the_margin_and_may_not_state_a_result() {
    let mut book = stranded();
    let mut seq = 5;
    for event in [
        Event::UnwindIntent(crate::box_arbitrage::execution::records::UnwindIntent {
            intent: INTENT.to_owned(),
            attempt: 1,
            legs: unwind_legs([40, 0, 0, 0]),
            reference_credit_units: 0,
        }),
        dispatched(0, BoxPhase::Unwind),
        fill(0, BoxPhase::Unwind, 0, 340, 15),
    ] {
        book.apply(&record(seq, event)).expect("the unwind lands");
        seq += 1;
    }

    let credit = i128::from(340 * 100_000) * 15;
    let premature = record(
        seq,
        Event::Unwound(crate::box_arbitrage::execution::records::Unwound {
            intent: INTENT.to_owned(),
            attempt: 1,
            offset_units: [15, 0, 0, 0],
            residual_units: [25, 0, 0, 0],
            credit_units: credit,
            charges_units: 200_000,
            realised_net_units: Some(0),
        }),
    );
    assert!(matches!(
        book.apply(&premature),
        Err(Refusal::Inconsistent { .. })
    ));

    book.apply(&record(
        seq,
        Event::Unwound(crate::box_arbitrage::execution::records::Unwound {
            intent: INTENT.to_owned(),
            attempt: 1,
            offset_units: [15, 0, 0, 0],
            residual_units: [25, 0, 0, 0],
            credit_units: credit,
            charges_units: 200_000,
            realised_net_units: None,
        }),
    ))
    .expect("a partial unwind is accepted");

    let held = book.get(INTENT).expect("the box is on the book");
    assert_eq!(held.state, BoxState::NeedsIntervention);
    assert_eq!(held.residual_units(), [25, 0, 0, 0]);
    assert_eq!(held.reserved.units(), MARGIN);
    assert_eq!(book.reservations().len(), 1);
    assert_eq!(
        book.realised(),
        crate::box_arbitrage::margin::budget::Ledger::default()
    );
}

#[test]
fn an_unwind_against_an_open_box_is_refused() {
    let mut book = opened();
    let wrong = record(
        99,
        Event::UnwindIntent(crate::box_arbitrage::execution::records::UnwindIntent {
            intent: INTENT.to_owned(),
            attempt: 1,
            legs: unwind_legs([100, 100, 100, 100]),
            reference_credit_units: 0,
        }),
    );
    assert!(matches!(
        book.apply(&wrong),
        Err(Refusal::WrongState { .. })
    ));
}

#[test]
fn a_refused_record_leaves_the_book_exactly_as_it_found_it() {
    let base = closing();
    let stranded = stranded();
    let flat = {
        let mut book = stranded.clone();
        for (at, event) in [
            Event::UnwindIntent(crate::box_arbitrage::execution::records::UnwindIntent {
                intent: INTENT.to_owned(),
                attempt: 1,
                legs: unwind_legs([40, 0, 0, 0]),
                reference_credit_units: 0,
            }),
            dispatched(0, BoxPhase::Unwind),
            fill(0, BoxPhase::Unwind, 0, 340, 15),
        ]
        .into_iter()
        .enumerate()
        {
            book.apply(&record(5 + at as u64, event))
                .expect("the unwind lands");
        }
        book
    };

    let refusals: Vec<(Book, Record)> = vec![
        (
            base.clone(),
            record(
                900,
                Event::Settled(Settled {
                    intent: INTENT.to_owned(),
                    reason: ExitReason::EdgeConverged,
                    exit_credit_units: exit_credit_units() + 1,
                    charges_incurred_units: 35_000_000,
                    realised_net_units: 0,
                }),
            ),
        ),
        (
            base.clone(),
            record(
                901,
                Event::ExitIntent(exit_intent_at(2, exit_credit_units())),
            ),
        ),
        (
            stranded.clone(),
            record(
                902,
                Event::UnwindIntent(crate::box_arbitrage::execution::records::UnwindIntent {
                    intent: INTENT.to_owned(),
                    attempt: 1,
                    legs: unwind_legs([90, 0, 0, 0]),
                    reference_credit_units: 0,
                }),
            ),
        ),
        (
            flat.clone(),
            record(
                903,
                Event::Unwound(crate::box_arbitrage::execution::records::Unwound {
                    intent: INTENT.to_owned(),
                    attempt: 1,
                    offset_units: [15, 0, 0, 0],
                    residual_units: [25, 0, 0, 0],
                    credit_units: i128::from(340 * 100_000) * 15,
                    charges_units: 200_000,
                    realised_net_units: Some(0),
                }),
            ),
        ),
        (
            stranded.clone(),
            record(904, fill(0, BoxPhase::Entry, 9, 351, 999)),
        ),
        (base.clone(), record(905, dispatched(0, BoxPhase::Unwind))),
        (
            opened(),
            record(
                906,
                Event::Intervention(Intervention {
                    intent: INTENT.to_owned(),
                    detail: "no exit is in progress".to_owned(),
                    exit_charges_units: 900_000,
                }),
            ),
        ),
    ];

    for (before, offending) in refusals {
        let mut after = before.clone();
        let refusal = after
            .apply(&offending)
            .expect_err("every record in this list must be refused");
        assert!(
            before.matches(&after),
            "{} mutated the book before refusing: {}",
            offending.event.label(),
            refusal.describe()
        );
    }
}

fn exit_intent_at(attempt: u32, credit: i128) -> ExitIntent {
    ExitIntent {
        intent: INTENT.to_owned(),
        attempt,
        reason: ExitReason::EdgeConverged,
        order_type: OrderType::Limit,
        legs: [
            leg_intent(0, Side::Sell, 352, QUANTITY),
            leg_intent(1, Side::Buy, 100, QUANTITY),
            leg_intent(2, Side::Sell, 352, QUANTITY),
            leg_intent(3, Side::Buy, 108, QUANTITY),
        ],
        closing_credit_units: credit,
        exit_charge_estimate_units: 20_000_000,
        net_pnl_units: 0,
        realisable_net_units: 0,
    }
}

const PARTIAL_EXIT_CHARGES: i128 = 900_000;

fn partly_closed() -> Book {
    let mut records = entry_legs_filled();
    let next = records.len() as u64 + 1;
    records.push(established(next));
    let first = records.len() as u64 + 1;
    for (seq, event) in (first..).zip([
        Event::ExitIntent(exit_intent_at(1, exit_credit_units())),
        dispatched(0, BoxPhase::Exit),
        fill(0, BoxPhase::Exit, 0, 352, QUANTITY),
        dispatched(1, BoxPhase::Exit),
        fill(1, BoxPhase::Exit, 0, 100, 40),
        Event::Intervention(Intervention {
            intent: INTENT.to_owned(),
            detail: "the closing book could not fill every leg at its limit".to_owned(),
            exit_charges_units: PARTIAL_EXIT_CHARGES,
        }),
    ]) {
        records.push(record(seq, event));
    }
    Book::replay(&records).expect("the partial exit replays")
}

fn partial_exit_credit() -> i128 {
    i128::from(352 * 100_000) * i128::from(QUANTITY) - i128::from(100 * 100_000) * 40
}

#[test]
fn a_partial_exit_offsets_the_legs_it_already_closed() {
    let book = partly_closed();
    let held = book.get(INTENT).expect("the box is on the book");

    assert_eq!(held.state, BoxState::NeedsIntervention);
    assert_eq!(
        held.residual_units(),
        [0, QUANTITY - 40, QUANTITY, QUANTITY]
    );
    assert_eq!(held.unwind_credit.units(), partial_exit_credit());
    assert_eq!(held.unwind_charges.units(), PARTIAL_EXIT_CHARGES);
    assert_eq!(held.reserved.units(), MARGIN);
    assert_eq!(book.reservations().len(), 1);
}

#[test]
fn an_unwind_after_a_partial_exit_cannot_close_a_leg_twice() {
    let mut book = partly_closed();
    let twice = record(
        999,
        Event::UnwindIntent(crate::box_arbitrage::execution::records::UnwindIntent {
            intent: INTENT.to_owned(),
            attempt: 1,
            legs: unwind_legs([QUANTITY, QUANTITY - 40, QUANTITY, QUANTITY]),
            reference_credit_units: 0,
        }),
    );

    assert!(matches!(
        book.apply(&twice),
        Err(Refusal::Inconsistent { .. })
    ));
}

#[test]
fn an_unwind_to_flat_after_a_partial_exit_counts_the_exit_it_follows() {
    let mut book = partly_closed();
    let remaining = [0, QUANTITY - 40, QUANTITY, QUANTITY];
    let mut seq = 500;
    let mut apply = |book: &mut Book, event: Event| {
        book.apply(&record(seq, event)).expect("the unwind lands");
        seq += 1;
    };
    apply(
        &mut book,
        Event::UnwindIntent(crate::box_arbitrage::execution::records::UnwindIntent {
            intent: INTENT.to_owned(),
            attempt: 1,
            legs: unwind_legs(remaining),
            reference_credit_units: 0,
        }),
    );
    for (leg, price) in [(1, 110), (2, 320), (3, 115)] {
        apply(&mut book, dispatched(leg, BoxPhase::Unwind));
        apply(
            &mut book,
            fill(leg, BoxPhase::Unwind, 0, price, remaining[leg]),
        );
    }

    let unwind_credit = -i128::from(110 * 100_000) * i128::from(QUANTITY - 40)
        + i128::from(320 * 100_000) * i128::from(QUANTITY)
        - i128::from(115 * 100_000) * i128::from(QUANTITY);
    let unwind_charges = 1_100_000;
    let realised = partial_exit_credit() + unwind_credit
        - filled_debit_units()
        - 15_000_000
        - PARTIAL_EXIT_CHARGES
        - unwind_charges;
    book.apply(&record(
        seq,
        Event::Unwound(crate::box_arbitrage::execution::records::Unwound {
            intent: INTENT.to_owned(),
            attempt: 1,
            offset_units: remaining,
            residual_units: [0; 4],
            credit_units: unwind_credit,
            charges_units: unwind_charges,
            realised_net_units: Some(realised),
        }),
    ))
    .expect("the box unwinds flat and the realised result counts the exit's credit and charges");

    let held = book.get(INTENT).expect("the box is on the book");
    assert_eq!(held.state, BoxState::Unwound);
    assert_eq!(held.residual_units(), [0; 4]);
    assert_eq!(book.reservations().len(), 0);
    assert_eq!(
        book.realised().realised_gains.units() - book.realised().realised_losses.units(),
        realised
    );
}

#[test]
fn every_realised_result_is_logged_with_the_moment_it_became_final() {
    let mut records = entry_legs_filled();
    let next = records.len() as u64 + 1;
    records.push(established(next));
    let length = records.len() as u64;
    records.extend(exit_records(length));
    let seq = records.len() as u64 + 1;
    let settle = record(
        seq,
        Event::Settled(Settled {
            intent: INTENT.to_owned(),
            reason: ExitReason::EdgeConverged,
            exit_credit_units: exit_credit_units(),
            charges_incurred_units: 35_000_000,
            realised_net_units: exit_credit_units() - filled_debit_units() - 35_000_000,
        }),
    );
    let settled_at = settle.at_ms;
    records.push(settle);
    let book = Book::replay(&records).expect("the round trip replays");

    assert_eq!(
        book.realised_log_of(Mode::Paper),
        vec![(
            settled_at,
            Money::from_units(exit_credit_units() - filled_debit_units() - 35_000_000)
        )]
    );
    assert!(
        book.realised_log_of(Mode::Live).is_empty(),
        "a paper box never counts toward a live budget"
    );
    assert!(
        opened().realised_log_of(Mode::Paper).is_empty(),
        "an open box has realised nothing"
    );
    assert!(
        partly_closed().realised_log_of(Mode::Paper).is_empty(),
        "nor has one that still holds a residual"
    );
}

#[test]
fn every_leg_of_a_box_still_holding_exposure_is_held_and_a_closed_box_holds_none() {
    let expiry = opened()
        .get(INTENT)
        .expect("the box is on the book")
        .entry
        .expiry
        .clone();
    let every_leg: std::collections::BTreeMap<i32, String> =
        crate::box_arbitrage::execution::support::SECURITY_IDS
            .into_iter()
            .map(|id| (id, expiry.clone()))
            .collect();
    assert_eq!(opened().held_legs(), every_leg);

    let mut book = closing();
    assert_eq!(
        book.held_legs(),
        every_leg,
        "a box between its exit fills and its settlement still needs a price"
    );

    let settle = record(
        999,
        Event::Settled(Settled {
            intent: INTENT.to_owned(),
            reason: ExitReason::EdgeConverged,
            exit_credit_units: exit_credit_units(),
            charges_incurred_units: 35_000_000,
            realised_net_units: exit_credit_units() - filled_debit_units() - 35_000_000,
        }),
    );
    book.apply(&settle).expect("the settlement lands");

    assert!(book.held_legs().is_empty());
}

#[path = "book/finished.rs"]
mod finished;
