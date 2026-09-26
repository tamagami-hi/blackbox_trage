use super::book::Book;
use super::boxes::BoxState;
use super::records::Mode;
use crate::box_arbitrage::margin::budget::Ledger;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct ModeTally {
    pub(crate) sent: usize,
    pub(crate) established: usize,
    pub(crate) settled: usize,
    pub(crate) aborted: usize,
    pub(crate) unwound: usize,
    pub(crate) open: usize,
    pub(crate) realised: Option<Ledger>,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct ModeTallies {
    pub(crate) paper: ModeTally,
    pub(crate) live: ModeTally,
}

pub(crate) fn tallies_of(book: &Book) -> ModeTallies {
    ModeTallies {
        paper: tally_of(book, Mode::Paper),
        live: tally_of(book, Mode::Live),
    }
}

pub(crate) fn tally_of(book: &Book, mode: Mode) -> ModeTally {
    let mut tally = ModeTally {
        realised: Ledger::of_since(&book.realised_log_of(mode), i64::MIN),
        ..ModeTally::default()
    };
    for held in book.iter().filter(|held| held.entry.mode == mode) {
        tally.sent += 1;
        tally.established += usize::from(held.position.is_some());
        match held.state {
            BoxState::Closed => tally.settled += 1,
            BoxState::Aborted => tally.aborted += 1,
            BoxState::Unwound => tally.unwound += 1,
            BoxState::Establishing
            | BoxState::Open
            | BoxState::Closing
            | BoxState::Unwinding
            | BoxState::NeedsIntervention => tally.open += 1,
        }
    }
    tally
}

#[cfg(test)]
#[path = "../../../tests/box_arbitrage/execution/tally.rs"]
mod tests;
