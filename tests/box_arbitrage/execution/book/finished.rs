use super::*;
use crate::box_arbitrage::execution::records::BoxPhase;
use crate::box_arbitrage::execution::support::{INTENT, twice_unwound};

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
