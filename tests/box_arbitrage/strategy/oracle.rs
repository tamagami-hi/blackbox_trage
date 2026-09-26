use super::*;
use crate::box_arbitrage::strategy::box_math::{BoxRequest, Direction, LegQuote, evaluate_entry};
use crate::box_arbitrage::strategy::fixtures::{
    book, flat_book, price_units, priced_legs, side, terms, two_level_leg,
};
use crate::common::fees::DHAN_NSE_OPTIONS;

fn request<'legs>(legs: &'legs [LegQuote; 4], direction: Direction) -> BoxRequest<'legs> {
    BoxRequest {
        legs,
        lower_strike_units: price_units(24_000),
        upper_strike_units: price_units(24_500),
        direction,
        lot_multiplier: 1,
    }
}

fn assert_agreement(legs: &[LegQuote; 4], lot_multiplier: u32) {
    let budgets = crate::box_arbitrage::strategy::fixtures::reference_budgets();
    for direction in [Direction::Long, Direction::Short] {
        let asked = BoxRequest {
            lot_multiplier,
            ..request(legs, direction)
        };
        let fast = evaluate_entry(&asked, &DHAN_NSE_OPTIONS, &budgets);
        let slow = evaluate_entry_slowly(&asked, &DHAN_NSE_OPTIONS, &budgets);

        match (fast, slow) {
            (Ok(fast), Ok(slow)) => {
                assert_eq!(fast.debit, slow.debit, "debit, {direction:?}");
                assert_eq!(
                    fast.gross_edge, slow.gross_edge,
                    "gross edge, {direction:?}"
                );
                assert_eq!(
                    fast.entry_charges, slow.entry_charges,
                    "entry charges, {direction:?}"
                );
                assert_eq!(
                    fast.exit_charge_estimate, slow.exit_charge_estimate,
                    "exit estimate, {direction:?}"
                );
                assert_eq!(
                    fast.expected_net, slow.expected_net,
                    "expected net, {direction:?}"
                );
            }
            (Err(fast), Err(slow)) => assert_eq!(fast, slow, "rejection, {direction:?}"),
            (fast, slow) => panic!(
                "the walk and the oracle disagree on availability: {fast:?} against {slow:?}"
            ),
        }
    }
}

#[test]
fn the_five_level_walk_agrees_with_the_unit_by_unit_oracle_on_a_partial_final_level() {
    assert_agreement(&priced_legs(), 1);
}

#[test]
fn they_agree_when_one_level_holds_the_whole_quantity() {
    let terms = terms();
    let legs = [
        LegQuote {
            depth: flat_book(349, 350, 100),
            terms,
        },
        LegQuote {
            depth: flat_book(100, 101, 100),
            terms,
        },
        LegQuote {
            depth: flat_book(329, 330, 100),
            terms,
        },
        LegQuote {
            depth: flat_book(104, 105, 100),
            terms,
        },
    ];
    assert_agreement(&legs, 1);
}

#[test]
fn they_agree_when_the_quantity_needs_every_one_of_the_five_levels() {
    let terms = terms();
    let stepped = |bid: i64, ask: i64| LegQuote {
        depth: book(
            [
                side(price_units(bid), 20),
                side(price_units(bid - 1), 20),
                side(price_units(bid - 2), 20),
                side(price_units(bid - 3), 20),
                side(price_units(bid - 4), 20),
            ],
            [
                side(price_units(ask), 20),
                side(price_units(ask + 1), 20),
                side(price_units(ask + 2), 20),
                side(price_units(ask + 3), 20),
                side(price_units(ask + 4), 20),
            ],
        ),
        terms,
    };
    let legs = [
        stepped(349, 350),
        stepped(100, 101),
        stepped(329, 330),
        stepped(104, 105),
    ];
    assert_agreement(&legs, 1);
}

#[test]
fn they_agree_that_an_insufficient_book_is_unavailable() {
    let mut legs = priced_legs();
    legs[3] = two_level_leg([104, 103], [105, 106], [10, 10]);
    assert_agreement(&legs, 1);
}

#[test]
fn they_agree_across_a_larger_lot_multiplier() {
    let terms = terms();
    let deep = |bid: i64, ask: i64| LegQuote {
        depth: flat_book(bid, ask, 250),
        terms,
    };
    let legs = [
        deep(349, 350),
        deep(100, 101),
        deep(329, 330),
        deep(104, 105),
    ];
    assert_agreement(&legs, 2);
}

#[test]
fn they_agree_when_absent_levels_sit_between_present_ones() {
    let terms = terms();
    let gapped = |bid: i64, ask: i64| LegQuote {
        depth: book(
            [
                side(price_units(bid), 40),
                crate::box_arbitrage::strategy::fixtures::absent(),
                side(price_units(bid - 2), 40),
                crate::box_arbitrage::strategy::fixtures::absent(),
                side(price_units(bid - 4), 40),
            ],
            [
                side(price_units(ask), 40),
                crate::box_arbitrage::strategy::fixtures::absent(),
                side(price_units(ask + 2), 40),
                crate::box_arbitrage::strategy::fixtures::absent(),
                side(price_units(ask + 4), 40),
            ],
        ),
        terms,
    };
    let legs = [
        gapped(349, 350),
        gapped(100, 101),
        gapped(329, 330),
        gapped(104, 105),
    ];
    assert_agreement(&legs, 1);
}

#[test]
fn the_oracle_prices_charges_head_by_head_and_still_matches_the_folded_card() {
    let legs = priced_legs();
    let budgets = crate::box_arbitrage::strategy::fixtures::reference_budgets();
    let asked = request(&legs, Direction::Long);

    let fast = evaluate_entry(&asked, &DHAN_NSE_OPTIONS, &budgets).expect("prices");
    let slow = evaluate_entry_slowly(&asked, &DHAN_NSE_OPTIONS, &budgets).expect("prices");

    let per_leg = crate::common::money::sum(fast.legs.iter().map(|leg| leg.entry_charges.total))
        .expect("sums");
    assert_eq!(
        per_leg, slow.entry_charges,
        "summing the four per-leg heads must equal the independently accumulated total, which is \
         what licenses folding fees into the side summaries"
    );
}
