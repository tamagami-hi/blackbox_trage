use super::*;
use crate::box_arbitrage::execution::records::BoxPhase;
use crate::box_arbitrage::execution::support::{
    INTENT, entry_legs_filled, exit_records, record, twice_unwound,
};

#[test]
fn a_finished_unwind_attempt_is_kept_beside_the_next_one() {
    let book = Book::replay(&twice_unwound()).expect("both attempts replay");
    let held = book.get(INTENT).expect("the box is on the book");

    assert_eq!(held.unwind.as_ref().map(|now| now.intent.attempt), Some(2));
    assert_eq!(held.finished.len(), 1);
    let first = &held.finished[0];
    assert_eq!((first.phase, first.attempt), (BoxPhase::Unwind, 1));
    assert_eq!(first.legs[0].filled_units, 20, "its fill is kept with it");
}

#[test]
fn a_second_exit_attempt_on_a_closing_box_is_refused_and_archives_nothing() {
    let mut book = closing();
    let length = entry_legs_filled().len() as u64 + 1;
    let first = exit_records(length)
        .into_iter()
        .next()
        .expect("the exit intent comes first");
    let Event::ExitIntent(mut again) = first.event else {
        panic!("the first exit record is its intent");
    };
    again.attempt = 2;

    let refusal = book
        .apply(&record(900, Event::ExitIntent(again)))
        .expect_err("only an open box may begin an exit");
    assert!(matches!(refusal, Refusal::WrongState { .. }));

    let held = book.get(INTENT).expect("the box is on the book");
    assert_eq!(held.exit.as_ref().map(|now| now.intent.attempt), Some(1));
    assert!(held.finished.is_empty(), "a refused record never mutates");
}
