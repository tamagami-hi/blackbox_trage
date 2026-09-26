use super::*;
use crate::box_arbitrage::strategy::fixtures::{absent, book, price_units, quantity, side};

#[test]
fn a_buy_consumes_ascending_asks_and_a_sell_consumes_descending_bids() {
    let depth = book(
        [
            side(price_units(100), 10),
            side(price_units(99), 10),
            absent(),
            absent(),
            absent(),
        ],
        [
            side(price_units(101), 10),
            side(price_units(102), 10),
            absent(),
            absent(),
            absent(),
        ],
    );

    let bought = walk(&depth, Side::Buy, quantity(15)).expect("fifteen units fit");
    assert_eq!(
        bought.turnover,
        Money::from_rupees(10 * 101 + 5 * 102),
        "a buy takes the cheapest asks first"
    );
    assert_eq!(bought.worst_price.units(), price_units(102));

    let sold = walk(&depth, Side::Sell, quantity(15)).expect("fifteen units fit");
    assert_eq!(
        sold.turnover,
        Money::from_rupees(10 * 100 + 5 * 99),
        "a sell takes the richest bids first"
    );
    assert_eq!(sold.worst_price.units(), price_units(99));
}

#[test]
fn an_exact_fit_on_the_first_level_uses_one_level() {
    let depth = book(
        [
            side(price_units(100), 50),
            absent(),
            absent(),
            absent(),
            absent(),
        ],
        [
            side(price_units(101), 50),
            absent(),
            absent(),
            absent(),
            absent(),
        ],
    );
    let summary = walk(&depth, Side::Buy, quantity(50)).expect("an exact fit");
    assert_eq!(summary.levels_used(), 1);
    assert_eq!(summary.turnover, Money::from_rupees(50 * 101));
}

#[test]
fn a_walk_that_needs_all_five_levels_uses_all_five() {
    let depth = book(
        [
            side(price_units(100), 10),
            side(price_units(99), 10),
            side(price_units(98), 10),
            side(price_units(97), 10),
            side(price_units(96), 10),
        ],
        [
            side(price_units(101), 10),
            side(price_units(102), 10),
            side(price_units(103), 10),
            side(price_units(104), 10),
            side(price_units(105), 10),
        ],
    );
    let summary = walk(&depth, Side::Buy, quantity(50)).expect("fifty units fit exactly");
    assert_eq!(summary.levels_used(), 5);
    assert_eq!(
        summary.turnover,
        Money::from_rupees(10 * (101 + 102 + 103 + 104 + 105))
    );
    assert_eq!(summary.worst_price.units(), price_units(105));
}

#[test]
fn one_unit_more_than_five_levels_hold_is_unavailable_rather_than_extrapolated() {
    let depth = book(
        [side(price_units(100), 10); 5],
        [side(price_units(101), 10); 5],
    );
    assert!(walk(&depth, Side::Buy, quantity(50)).is_some());
    assert_eq!(walk(&depth, Side::Buy, quantity(51)), None);
}

#[test]
fn an_unavailable_level_is_skipped_rather_than_ending_the_walk() {
    let depth = book(
        [side(price_units(100), 10); 5],
        [
            side(price_units(101), 10),
            absent(),
            side(price_units(103), 10),
            absent(),
            absent(),
        ],
    );
    let summary = walk(&depth, Side::Buy, quantity(20)).expect("two present levels hold twenty");
    assert_eq!(summary.levels_used(), 2);
    assert_eq!(summary.turnover, Money::from_rupees(10 * 101 + 10 * 103));
}

#[test]
fn a_priced_level_with_no_quantity_is_not_liquidity() {
    let depth = book(
        [side(price_units(100), 10); 5],
        [
            side(price_units(101), 0),
            side(price_units(102), 10),
            absent(),
            absent(),
            absent(),
        ],
    );
    let summary = walk(&depth, Side::Buy, quantity(10)).expect("the second level holds ten");
    assert_eq!(summary.turnover, Money::from_rupees(10 * 102));
}

#[test]
fn an_empty_side_has_no_summary() {
    let depth = book([absent(); 5], [absent(); 5]);
    assert_eq!(walk(&depth, Side::Buy, quantity(1)), None);
    assert_eq!(walk(&depth, Side::Sell, quantity(1)), None);
}

#[test]
fn the_limit_price_comes_from_the_worst_consumed_price_not_the_average() {
    let depth = book(
        [
            side(price_units(100), 10),
            side(price_units(99), 10),
            absent(),
            absent(),
            absent(),
        ],
        [
            side(price_units(101), 10),
            side(price_units(102), 10),
            absent(),
            absent(),
            absent(),
        ],
    );

    let bought = walk(&depth, Side::Buy, quantity(20)).expect("twenty units fit");
    let average = bought.turnover.units() / 20;
    assert_eq!(
        average,
        i128::from(price_units(101) + price_units(1) / 2),
        "the average sits between the two levels"
    );
    assert_eq!(
        bought.limit_price(5_000).map(Price::units),
        Some(price_units(102)),
        "a buy limit is the worst ask consumed, never the average"
    );

    let sold = walk(&depth, Side::Sell, quantity(20)).expect("twenty units fit");
    assert_eq!(
        sold.limit_price(5_000).map(Price::units),
        Some(price_units(99)),
        "a sell limit is the worst bid consumed"
    );
}

#[test]
fn a_reversed_side_is_its_opposite_and_reverses_back() {
    assert_eq!(Side::Buy.reversed(), Side::Sell);
    assert_eq!(Side::Sell.reversed(), Side::Buy);
    assert_eq!(Side::Buy.reversed().reversed(), Side::Buy);
}

#[test]
fn the_touch_is_the_best_real_quote_and_ignores_the_depth_behind_it() {
    let depth = book(
        [
            side(price_units(100), 0),
            side(price_units(99), 5),
            side(price_units(98), 500),
            absent(),
            absent(),
        ],
        [
            side(price_units(101), 1),
            side(price_units(110), 500),
            absent(),
            absent(),
            absent(),
        ],
    );

    let buy = touch(&depth, Side::Buy, quantity(50)).expect("the ask has a quote");
    assert_eq!(buy.worst_price.units(), price_units(101));
    assert_eq!(
        buy.turnover,
        Money::from_rupees(50 * 101),
        "quantity awareness off prices the whole quantity at the best ask, one lot or not"
    );
    assert_eq!(buy.levels_used(), 1);

    let sell = touch(&depth, Side::Sell, quantity(50)).expect("a bid is quoted");
    assert_eq!(
        sell.worst_price.units(),
        price_units(99),
        "a priced level with no quantity is a cleared level, not the best bid"
    );

    let empty = book([absent(); 5], [side(price_units(101), 0); 5]);
    assert!(touch(&empty, Side::Sell, quantity(1)).is_none());
    assert!(touch(&empty, Side::Buy, quantity(1)).is_none());
}

#[test]
fn the_depth_pad_takes_its_share_off_every_level_rounding_down() {
    let mut depth: Depth = Default::default();
    depth[0].ask.price_units = Some(100_000);
    depth[0].ask.quantity = 100;
    depth[1].ask.price_units = Some(105_000);
    depth[1].ask.quantity = 7;
    depth[0].bid.price_units = Some(95_000);
    depth[0].bid.quantity = 50;

    let thinner = padded(&depth, 10);
    assert_eq!(
        (
            thinner[0].ask.quantity,
            thinner[1].ask.quantity,
            thinner[0].bid.quantity
        ),
        (90, 6, 45),
        "7 less 10% is 6.3 and the pad never rounds liquidity up"
    );
    assert_eq!(
        thinner[1].ask.price_units,
        Some(105_000),
        "prices are untouched"
    );
    assert_eq!(padded(&depth, 0), depth);
}
