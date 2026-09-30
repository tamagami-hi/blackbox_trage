use super::*;
use crate::box_arbitrage::execution::support::{QUANTITY, depth_of, leg_intent, units};
use crate::common::depth::Side;

#[test]
fn a_buy_takes_the_ask_and_stops_at_its_limit() {
    let depth = depth_of(&[(349, 60)], &[(350, 60), (352, 60)]);
    let leg = leg_intent(0, Side::Buy, 351, QUANTITY);
    let mut liquidity = Liquidity::default();
    let outcome = liquidity.take(&depth, &leg);
    assert_eq!(outcome.filled_units, 60);
    assert_eq!(
        outcome.fills().copied().collect::<Vec<_>>(),
        vec![PaperFill {
            price_units: units(350),
            quantity_units: 60
        }]
    );
}

#[test]
fn a_sell_takes_the_bid_and_stops_below_its_limit() {
    let depth = depth_of(&[(104, 40), (102, 60)], &[(105, 60)]);
    let leg = leg_intent(3, Side::Sell, 103, QUANTITY);
    let mut liquidity = Liquidity::default();
    let outcome = liquidity.take(&depth, &leg);
    assert_eq!(outcome.filled_units, 40);
}

#[test]
fn price_improvement_fills_at_the_resting_price_not_the_limit() {
    let depth = depth_of(&[(349, 100)], &[(348, 100)]);
    let leg = leg_intent(0, Side::Buy, 351, QUANTITY);
    let mut liquidity = Liquidity::default();
    let outcome = liquidity.take(&depth, &leg);
    assert_eq!(outcome.filled_units, 100);
    assert_eq!(
        outcome.fills().next().map(|fill| fill.price_units),
        Some(units(348))
    );
}

#[test]
fn several_levels_fill_at_their_own_prices() {
    let depth = depth_of(&[(349, 60)], &[(350, 60), (351, 60)]);
    let leg = leg_intent(0, Side::Buy, 351, QUANTITY);
    let mut liquidity = Liquidity::default();
    let outcome = liquidity.take(&depth, &leg);
    assert_eq!(outcome.filled_units, 100);
    let prices: Vec<_> = outcome
        .fills()
        .map(|fill| (fill.price_units, fill.quantity_units))
        .collect();
    assert_eq!(prices, vec![(units(350), 60), (units(351), 40)]);
}

#[test]
fn a_thin_book_fills_partially_rather_than_refusing() {
    let depth = depth_of(&[(349, 60)], &[(350, 30)]);
    let leg = leg_intent(0, Side::Buy, 351, QUANTITY);
    let mut liquidity = Liquidity::default();
    let outcome = liquidity.take(&depth, &leg);
    assert_eq!(outcome.filled_units, 30);
}

#[test]
fn an_absent_level_is_skipped_rather_than_trusted() {
    let mut depth = depth_of(&[(349, 60)], &[(350, 60), (351, 60)]);
    depth[0].ask.quantity = 0;
    let leg = leg_intent(0, Side::Buy, 351, QUANTITY);
    let mut liquidity = Liquidity::default();
    let outcome = liquidity.take(&depth, &leg);
    assert_eq!(outcome.filled_units, 60);
    assert_eq!(
        outcome.fills().next().map(|fill| fill.price_units),
        Some(units(351))
    );
}

#[test]
fn two_boxes_cannot_be_filled_from_the_same_resting_units() {
    let depth = depth_of(&[(349, 200)], &[(350, 120)]);
    let leg = leg_intent(0, Side::Buy, 351, QUANTITY);
    let mut liquidity = Liquidity::default();

    let first = liquidity.take(&depth, &leg);
    assert_eq!(first.filled_units, 100);

    let second = liquidity.take(&depth, &leg);
    assert_eq!(second.filled_units, 20);

    let third = liquidity.take(&depth, &leg);
    assert_eq!(third.filled_units, 0);
}

#[test]
fn buying_a_contract_does_not_consume_the_bids_a_later_sell_needs() {
    let depth = depth_of(&[(349, 100)], &[(350, 100)]);
    let bought = leg_intent(0, Side::Buy, 351, QUANTITY);
    let sold = leg_intent(0, Side::Sell, 348, QUANTITY);
    let mut liquidity = Liquidity::default();

    assert_eq!(liquidity.take(&depth, &bought).filled_units, 100);
    assert_eq!(liquidity.take(&depth, &sold).filled_units, 100);
}

#[test]
fn a_limit_worse_than_every_level_fills_nothing() {
    let depth = depth_of(&[(349, 100)], &[(350, 100)]);
    let leg = leg_intent(0, Side::Buy, 349, QUANTITY);
    let mut liquidity = Liquidity::default();
    assert_eq!(liquidity.take(&depth, &leg).filled_units, 0);
}

#[test]
fn a_paper_leg_invents_no_liquidity_the_book_does_not_show() {
    let depth = depth_of(&[(349, 60)], &[(350, 30)]);
    let leg = leg_intent(0, Side::Buy, 351, QUANTITY);
    let mut liquidity = Liquidity::default();
    let outcome = liquidity.take(&depth, &leg);
    assert_eq!(outcome.filled_units, 30);
}

#[test]
fn a_paper_leg_cannot_take_units_another_box_already_took() {
    let depth = depth_of(&[(349, 200)], &[(350, 120)]);
    let leg = leg_intent(0, Side::Buy, 351, QUANTITY);
    let mut liquidity = Liquidity::default();

    assert_eq!(liquidity.take(&depth, &leg).filled_units, 100);
    assert_eq!(liquidity.take(&depth, &leg).filled_units, 20);
}

#[test]
fn units_one_box_took_stay_taken_for_the_next_until_the_book_changes() {
    let depth = depth_of(&[(349, 60)], &[(350, 60), (352, 60)]);
    let leg = leg_intent(0, Side::Buy, 352, 100);
    let mut first = Liquidity::default();
    assert_eq!(first.take(&depth, &leg).filled_units, 100);
    let mut books = PaperBooks::default();
    books.absorb(&first, &[(leg, depth)]);

    assert_eq!(books.consumed_on(leg.security_id, Side::Buy, &depth), 100);
    let mut second = Liquidity::taken([(
        leg.security_id,
        Side::Buy,
        books.consumed_on(leg.security_id, Side::Buy, &depth),
    )]);
    assert_eq!(
        second.take(&depth, &leg).filled_units,
        20,
        "a second box on the same book finds only what the first left"
    );

    let moved = depth_of(&[(349, 60)], &[(350, 61), (352, 60)]);
    assert_eq!(
        books.consumed_on(leg.security_id, Side::Buy, &moved),
        0,
        "a new book starts whole"
    );
}
