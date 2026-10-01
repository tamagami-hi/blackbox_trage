use super::*;
use crate::box_arbitrage::execution::book::Book;
use crate::box_arbitrage::execution::support::{INTENT, QUANTITY, entry_legs_filled, units};

fn filled_at(prices: [i64; 4]) -> Vec<Record> {
    entry_legs_filled()
        .into_iter()
        .map(|mut held| {
            if let Event::Fill(fill) = &mut held.event {
                fill.price_units = units(prices[fill.leg]);
            }
            held
        })
        .collect()
}

fn figures_of(journal: &[Record]) -> FigureRow {
    let book = Book::replay(journal).expect("the entry replays");
    figure_row(book.get(INTENT).expect("the box is on the book"), journal)
        .expect("its figures project")
}

#[test]
fn slippage_is_signed_so_a_worse_fill_is_positive_on_either_side() {
    let worse = figures_of(&filled_at([352, 98, 331, 103]));
    let one_rupee_on_the_box = units(1) * i64::from(QUANTITY);
    assert_eq!(worse.entry_slippage_units, Some(2 * one_rupee_on_the_box));

    let better = figures_of(&filled_at([350, 99, 331, 104]));
    assert_eq!(better.entry_slippage_units, Some(-2 * one_rupee_on_the_box));
}

#[test]
fn the_stage_times_come_from_the_journal() {
    let journal = entry_legs_filled();
    let figures = figures_of(&journal);
    let last_fill = journal
        .iter()
        .filter(|held| matches!(held.event, Event::Fill(_)))
        .map(|held| held.at_ms)
        .max();
    assert_eq!(figures.signalled_at_ms, journal[0].at_ms);
    assert_eq!(figures.first_dispatched_at_ms, Some(journal[1].at_ms));
    assert_eq!(figures.entry_filled_at_ms, last_fill);
    assert_eq!(figures.trading_day, "2026-09-23");
}

#[test]
fn a_partial_entry_has_no_fill_time_and_no_slippage() {
    let mut journal = entry_legs_filled();
    let last_fill = journal
        .iter()
        .rposition(|held| matches!(held.event, Event::Fill(_)))
        .expect("a fill exists");
    journal.truncate(last_fill);
    let figures = figures_of(&journal);
    assert_eq!(figures.entry_filled_at_ms, None);
    assert_eq!(figures.entry_slippage_units, None);
}
