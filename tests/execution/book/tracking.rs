use super::*;
use crate::execution::records::Event;
use crate::execution::support::{INTENT, dispatched, entry, record};

fn opened() -> (Book, u64) {
    let records = vec![record(1, Event::EntryIntent(entry(45_000)))];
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
