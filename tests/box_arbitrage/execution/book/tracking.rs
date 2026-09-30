use super::*;
use crate::box_arbitrage::execution::records::Event;
use crate::box_arbitrage::execution::support::{INTENT, dispatched, entry, record};

fn opened() -> (Book, u64) {
    let records = vec![record(1, Event::EntryIntent(Box::new(entry(45_000))))];
    (Book::replay(&records).expect("the entry opens"), 2)
}

fn apply(book: &mut Book, seq: u64, event: Event) -> Result<(), Refusal> {
    let mut trial = book.clone();
    let applied = trial.apply(&record(seq, event));
    if applied.is_ok() {
        *book = trial;
    }
    applied
}

#[test]
fn a_leg_dispatched_under_another_legs_id_is_refused_and_writes_nothing() {
    let (mut book, seq) = opened();
    let Event::Dispatched(mut crossed) = dispatched(2, BoxPhase::Entry) else {
        panic!("the helper builds a dispatch");
    };
    crossed.correlation = correlation(INTENT, BoxPhase::Entry, 0, 1);

    let refused = book.apply(&record(seq, Event::Dispatched(crossed)));
    assert!(
        matches!(refused, Err(Refusal::Inconsistent { .. })),
        "{refused:?}"
    );
    assert!(
        book.get(INTENT).expect("the box").legs[2]
            .correlation
            .is_none(),
        "a refused dispatch must not mark the leg sent"
    );

    apply(&mut book, seq, dispatched(2, BoxPhase::Entry)).expect("the derived id is accepted");
}

#[test]
fn one_broker_order_cannot_be_acknowledged_for_two_legs() {
    let (mut book, mut seq) = opened();
    for leg in [0, 1] {
        apply(&mut book, seq, dispatched(leg, BoxPhase::Entry)).expect("dispatched");
        seq += 1;
    }
    let acknowledge = |leg: usize, broker_ref: &str| {
        Event::Acknowledged(Acknowledged {
            intent: INTENT.to_owned(),
            phase: BoxPhase::Entry,
            leg,
            broker_ref: broker_ref.to_owned(),
        })
    };
    apply(&mut book, seq, acknowledge(0, "1123581321")).expect("the first leg takes the order");
    apply(&mut book, seq + 1, acknowledge(0, "1123581321"))
        .expect("the same leg hearing its own order again is a duplicate, not a conflict");

    let refused = apply(&mut book, seq + 2, acknowledge(1, "1123581321"));
    assert!(
        matches!(refused, Err(Refusal::Inconsistent { .. })),
        "{refused:?}"
    );
    assert!(
        book.get(INTENT).expect("the box").legs[1]
            .broker_ref
            .is_none()
    );
}

fn established_book() -> Book {
    let mut records = crate::box_arbitrage::execution::support::entry_legs_filled();
    let next = records.len() as u64 + 1;
    records.push(crate::box_arbitrage::execution::support::established(next));
    Book::replay(&records).expect("the box establishes")
}

fn exit_with(legs: [LegIntent; BOX_LEGS]) -> Event {
    Event::ExitIntent(crate::box_arbitrage::execution::records::ExitIntent {
        intent: INTENT.to_owned(),
        attempt: 1,
        reason: crate::box_arbitrage::strategy::box_math::ExitReason::EdgeConverged,
        order_type: crate::control::profiles::OrderType::Limit,
        legs,
        closing_credit_units: 0,
        exit_charge_estimate_units: 0,
        net_pnl_units: 0,
        realisable_net_units: 0,
    })
}

fn closing_legs() -> [LegIntent; BOX_LEGS] {
    use crate::box_arbitrage::execution::support::{QUANTITY, leg_intent};
    use crate::common::depth::Side;
    [
        leg_intent(0, Side::Sell, 352, QUANTITY),
        leg_intent(1, Side::Buy, 100, QUANTITY),
        leg_intent(2, Side::Sell, 352, QUANTITY),
        leg_intent(3, Side::Buy, 108, QUANTITY),
    ]
}

#[test]
fn an_exit_must_close_the_contracts_the_box_holds_on_the_reversed_side() {
    let book = established_book();
    let seq = 100;

    let mut elsewhere = closing_legs();
    elsewhere[2].security_id = 99_999;
    let mut trial = book.clone();
    assert!(
        matches!(
            trial.apply(&record(seq, exit_with(elsewhere))),
            Err(Refusal::Inconsistent { .. })
        ),
        "closing a contract the box never bought would open a new position"
    );
    assert_eq!(
        trial.get(INTENT).expect("the box").state,
        crate::box_arbitrage::execution::boxes::BoxState::Open,
        "a refused exit leaves the box open"
    );

    let mut same_side = closing_legs();
    same_side[1].side = crate::common::depth::Side::Sell;
    assert!(matches!(
        book.clone().apply(&record(seq, exit_with(same_side))),
        Err(Refusal::Inconsistent { .. })
    ));

    book.clone()
        .apply(&record(seq, exit_with(closing_legs())))
        .expect("the held contracts, reversed, close the box");
}

#[test]
fn an_unwind_must_name_the_contract_it_offsets() {
    let mut legs = crate::box_arbitrage::execution::support::unwind_legs([40, 0, 0, 0]);
    legs[0].security_id = 99_999;
    let refused = crate::box_arbitrage::execution::support::stranded().apply(&record(
        5,
        Event::UnwindIntent(crate::box_arbitrage::execution::records::UnwindIntent {
            intent: INTENT.to_owned(),
            attempt: 1,
            legs,
            reference_credit_units: 0,
        }),
    ));
    assert!(
        matches!(refused, Err(Refusal::Inconsistent { .. })),
        "{refused:?}"
    );
}

#[test]
fn a_box_must_hold_four_different_contracts() {
    let mut twice = entry(45_000);
    twice.legs[3].security_id = twice.legs[0].security_id;
    let refused = Book::default().apply(&record(1, Event::EntryIntent(Box::new(twice))));
    assert!(
        matches!(refused, Err(Refusal::Inconsistent { .. })),
        "{refused:?}"
    );
}
