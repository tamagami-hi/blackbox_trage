use std::sync::Arc;

use super::*;
use crate::box_arbitrage::execution::synthetic::entry_book;
use crate::box_arbitrage::execution::walkthrough::order;
use crate::box_arbitrage::strategy::box_math::Role;
use crate::box_arbitrage::strategy::box_math::plan_exit;
use crate::common::money::{PRICE_UNITS_PER_RUPEE, Price};
use crate::dhan::depth_packets::DeepLevels;
use crate::dhan::feed_packets::DEPTH_LEVELS;
use crate::market_data::deep::DeepQuote;

const RUPEE: i64 = PRICE_UNITS_PER_RUPEE as i64;
const REVISIONS: [u64; BOX_LEGS] = [11, 12, 13, 14];
const UPPER_CALL: usize = 1;
const UPPER_PUT: usize = 2;
const WITHIN_FIVE: super::super::cover::Deeper = [None; BOX_LEGS];

fn feed_order() -> EntryOrder {
    let mut placed = order(&entry_book()).expect("the fixture prices");
    placed.quoting.book_revisions = REVISIONS;
    placed.quoting.generation = 3;
    placed.budgets.entry_gate = placed.proposal.expected_net;
    placed
}

fn feed_books() -> [Depth; BOX_LEGS] {
    let book = entry_book();
    std::array::from_fn(|at| book[at].depth)
}

fn shifted(depth: Depth, side: Side, rupees: i64) -> Depth {
    depth.map(|mut level| {
        let resting = match side {
            Side::Buy => &mut level.ask,
            Side::Sell => &mut level.bid,
        };
        resting.price_units = resting.price_units.map(|units| units + rupees * RUPEE);
        level
    })
}

fn dead_upper_strike() -> [Depth; BOX_LEGS] {
    let mut books = feed_books();
    books[UPPER_CALL] = shifted(books[UPPER_CALL], Side::Sell, -10);
    books[UPPER_PUT] = shifted(books[UPPER_PUT], Side::Buy, 10);
    books
}

#[test]
fn a_box_the_feed_qualifies_but_dhans_quote_does_not_is_refused_before_any_order() {
    let placed = feed_order();
    assert!(placed.proposal.expected_net >= placed.budgets.entry_gate);

    let refusal = confirm_entry(placed, &dead_upper_strike())
        .expect_err("the upper strike's real quotes take the box below its gate");

    assert!(refusal.detail.contains("gate"), "{}", refusal.detail);
    assert_eq!(
        refusal.refutation.stale,
        [None, Some(12), Some(13), None],
        "only the legs Dhan disagreed on hold the box back"
    );
    assert_eq!(refusal.refutation.generation, 3);
}

#[test]
fn a_box_dhan_confirms_is_priced_from_dhans_book_not_the_feeds() {
    let mut books = feed_books();
    books[0] = shifted(books[0], Side::Buy, -1);
    let placed = feed_order();
    let feed_net = placed.proposal.expected_net;

    let confirmed = confirm_entry(placed, &books).expect("a cheaper call still qualifies");

    assert_eq!(
        confirmed.proposal.legs[0].limit.units(),
        350 * RUPEE,
        "the walk now ends on the 350 level where the feed's ended on 351"
    );
    assert_eq!(confirmed.proposal.legs[0].depth, books[0]);
    assert!(confirmed.proposal.expected_net > feed_net);
}

#[test]
fn a_quote_that_cannot_fill_a_leg_refuses_the_box_and_names_the_leg() {
    let mut books = feed_books();
    books[3] = Depth::default();

    let refusal = confirm_entry(feed_order(), &books).expect_err("the lower put is empty");

    assert!(
        refusal.detail.contains(Role::LowerPut.label()),
        "{}",
        refusal.detail
    );
    assert_eq!(refusal.refutation.stale, [None, None, None, Some(14)]);
}

#[test]
fn a_refused_box_stays_held_back_until_a_leg_dhan_disagreed_on_moves() {
    let refusal = confirm_entry(feed_order(), &dead_upper_strike()).expect_err("refused");
    let held = refusal.refutation;
    let ids = held.security_ids;
    let direction = held.direction;

    assert!(held.still_holds(ids, direction, 3, REVISIONS, 0));
    assert!(
        held.still_holds(ids, direction, 3, [90, 12, 13, 91], 0),
        "the legs that traded normally may move freely"
    );
    assert!(
        !held.still_holds(ids, direction, 3, [11, 40, 13, 14], 0),
        "a new book on a disputed leg earns a fresh look"
    );
    assert!(
        !held.still_holds(ids, direction, 4, REVISIONS, 0),
        "a new feed generation starts over"
    );
}

#[test]
fn an_unreadable_quote_holds_the_box_back_on_every_leg() {
    let placed = feed_order();
    let refusal = refused(&placed, None, "timed out");
    assert_eq!(refusal.refutation.stale, REVISIONS.map(Some));
}

fn selling(quantity: u32, limit_rupees: i64) -> UnwindLeg {
    UnwindLeg {
        role: Role::UpperCall,
        side: Side::Sell,
        security_id: 57_100,
        quantity_units: quantity,
        limit: Price::from_units(limit_rupees * RUPEE),
        reference_turnover: Money::ZERO,
        depth: Depth::default(),
        tick_units: 5_000,
    }
}

fn unwinding(leg: UnwindLeg) -> UnwindOrder {
    let idle = UnwindLeg {
        quantity_units: 0,
        limit: None,
        ..leg
    };
    UnwindOrder {
        intent: Arc::from("2026-09-25-000117"),
        legs: [idle, leg, idle, idle],
        reference_credit: Money::ZERO,
        card: crate::common::fees::DHAN_NSE_OPTIONS,
    }
}

#[test]
fn an_unwind_sells_at_dhans_bid_rather_than_the_feeds() {
    let books = feed_books();
    let order = unwinding(selling(80, 106));

    let repriced = confirm_unwind(order, &books, &WITHIN_FIVE);

    assert_eq!(
        repriced.legs[UPPER_CALL].limit.map(Price::units),
        Some(99 * RUPEE),
        "eighty units walk the 100 and 99 bids, not the stale 106"
    );
    assert!(repriced.reference_credit > Money::ZERO);
}

#[test]
fn an_unwind_larger_than_dhans_book_crosses_to_its_deepest_bid() {
    let books = feed_books();
    let repriced = confirm_unwind(unwinding(selling(1_000, 106)), &books, &WITHIN_FIVE);
    assert_eq!(
        repriced.legs[UPPER_CALL].limit.map(Price::units),
        Some(99 * RUPEE)
    );
}

#[test]
fn an_unwind_with_no_bid_at_dhan_keeps_the_feeds_price() {
    let mut books = feed_books();
    books[UPPER_CALL] = Depth::default();
    let repriced = confirm_unwind(unwinding(selling(50, 106)), &books, &WITHIN_FIVE);
    assert_eq!(
        repriced.legs[UPPER_CALL].limit.map(Price::units),
        Some(106 * RUPEE)
    );
}

fn held_open() -> crate::box_arbitrage::strategy::box_math::OpenBox {
    let proposal = feed_order().proposal;
    crate::box_arbitrage::strategy::box_math::OpenBox {
        direction: proposal.direction,
        width_units: proposal.width_units,
        quantity: proposal.quantity,
        filled_debit: proposal.debit,
        gross_edge_at_entry: proposal.gross_edge,
        expected_net_at_entry: proposal.expected_net,
        entry_charges_incurred: proposal.entry_charges,
    }
}

fn exit_on_feed(forced: Forced) -> ExitOrder {
    use crate::box_arbitrage::execution::synthetic::{closing_book, exit_policy};
    use crate::common::fees::DHAN_NSE_OPTIONS;
    let position = held_open();
    let feed = closing_book();
    let closing = plan_exit(&position, &feed, &DHAN_NSE_OPTIONS).expect("the feed closes it");
    let economics =
        evaluate_exit(&position, &closing, &exit_policy(), forced).expect("the exit prices");
    ExitOrder {
        intent: Arc::from("2026-09-25-000132"),
        reason: economics.reason.expect("the feed's book signals an exit"),
        closing,
        security_ids: feed_order().proposal.identity.security_ids,
        quotes: std::array::from_fn(|at| feed[at].depth),
        closing_credit: economics.closing_credit,
        exit_charge_estimate: economics.exit_charge_estimate,
        net_pnl: economics.net_pnl,
        realisable_net: economics.realisable_net,
        card: DHAN_NSE_OPTIONS,
        order_type: crate::control::profiles::OrderType::Limit,
        aggressive_limit_ticks: 0,
        basis: crate::box_arbitrage::execution::orders::ExitBasis {
            position,
            policy: exit_policy(),
            forced,
            terms: std::array::from_fn(|at| feed[at].terms),
            generation: 3,
            book_revisions: REVISIONS,
        },
    }
}

#[test]
fn a_profit_capture_the_feed_shows_but_dhans_quote_does_not_keeps_the_box_open() {
    let refusal = confirm_exit(exit_on_feed(Forced::No), &feed_books(), &WITHIN_FIVE)
        .expect_err("at the entry book there is no profit to capture");
    assert_eq!(
        refusal.refused,
        crate::box_arbitrage::execution::orders::Refused::Exit
    );
    assert!(refusal.detail.contains("stays open"), "{}", refusal.detail);
    assert!(refusal.refutation.stale.iter().any(Option::is_some));
}

#[test]
fn a_drain_goes_out_at_dhans_prices_whatever_they_show() {
    let books = feed_books();
    let drained = confirm_exit(exit_on_feed(Forced::Drain), &books, &WITHIN_FIVE)
        .expect("a forced exit is never held back");
    assert_eq!(
        drained.quotes, books,
        "the paper fill and the limits use Dhan's book"
    );
    assert!(drained.realisable_net < exit_on_feed(Forced::Drain).realisable_net);
}

#[test]
fn an_exit_dhan_confirms_is_priced_from_dhans_book() {
    let feed = crate::box_arbitrage::execution::synthetic::closing_book();
    let books: [Depth; BOX_LEGS] = std::array::from_fn(|at| feed[at].depth);
    let signalled = exit_on_feed(Forced::No);
    let confirmed =
        confirm_exit(signalled.clone(), &books, &WITHIN_FIVE).expect("the same book confirms it");
    assert_eq!(confirmed.quotes, books);
    assert_eq!(confirmed.realisable_net, signalled.realisable_net);
}

fn thin(depth: Depth) -> Depth {
    depth.map(|mut level| {
        level.bid.quantity = level.bid.quantity.min(1);
        level.ask.quantity = level.ask.quantity.min(1);
        level
    })
}

#[test]
fn a_drain_dhans_book_cannot_fill_goes_out_at_limits_walked_on_dhans_quote() {
    let mut books = feed_books();
    books[UPPER_CALL] = thin(books[UPPER_CALL]);
    let signalled = exit_on_feed(Forced::Drain);

    let drained = confirm_exit(signalled.clone(), &books, &WITHIN_FIVE)
        .expect("a forced exit is never held back");

    assert_eq!(drained.quotes, books, "the limits come from Dhan's quote");
    let quantity = signalled.basis.position.quantity;
    for (at, (leg, book)) in drained.closing.iter().zip(&books).enumerate() {
        let tick = signalled.basis.terms[at].tick_size_units;
        let expected = walk(book, leg.side, quantity)
            .and_then(|summary| summary.limit_price(tick))
            .or_else(|| deepest(&ladder(book, None, leg.side)))
            .expect("Dhan's quote shows the leg's side");
        assert_eq!(leg.limit_price, expected, "leg {at}");
    }
    assert!(
        walk(
            &books[UPPER_CALL],
            drained.closing[UPPER_CALL].side,
            quantity
        )
        .is_none(),
        "the thin leg cannot be walked, so it takes the deepest of five"
    );
    assert_eq!(
        drained.closing[UPPER_CALL].limit_price,
        deepest(&ladder(
            &books[UPPER_CALL],
            None,
            drained.closing[UPPER_CALL].side
        ))
        .expect("a deepest level")
    );
}

fn deepened(depth: Depth, step_units: i64) -> Depth {
    let mut deep = depth;
    for level in 2..crate::dhan::feed_packets::DEPTH_LEVELS {
        let from = deep[level - 1];
        deep[level].bid = DepthSide {
            price_units: from.bid.price_units.map(|price| price - step_units),
            quantity: 60,
            orders: 1,
        };
        deep[level].ask = DepthSide {
            price_units: from.ask.price_units.map(|price| price + step_units),
            quantity: 60,
            orders: 1,
        };
    }
    deep
}

fn covered_exit(forced: Forced) -> ExitOrder {
    let mut signalled = exit_on_feed(forced);
    signalled.basis.policy.depth_cover = std::num::NonZeroU32::new(2);
    signalled
}

fn closing_books(step_units: i64) -> [Depth; BOX_LEGS] {
    let feed = crate::box_arbitrage::execution::synthetic::closing_book();
    std::array::from_fn(|at| deepened(feed[at].depth, step_units))
}

#[test]
fn a_merit_exit_waits_while_a_book_holds_less_than_its_cover() {
    let feed = crate::box_arbitrage::execution::synthetic::closing_book();
    let books: [Depth; BOX_LEGS] = std::array::from_fn(|at| feed[at].depth);

    let refusal = confirm_exit(covered_exit(Forced::No), &books, &WITHIN_FIVE)
        .expect_err("two levels of 100 cannot hold twice the 100 held");

    assert!(refusal.detail.contains("EXT-7"), "{}", refusal.detail);
    assert!(
        refusal.refutation.stale.iter().any(Option::is_some),
        "it waits for the book to move"
    );
}

#[test]
fn a_covered_merit_exit_goes_at_the_level_its_cover_reaches() {
    let books = closing_books(RUPEE / 20);
    let signalled = covered_exit(Forced::No);
    let quantity = signalled.basis.position.quantity;
    let covered = crate::common::money::Quantity::from_units(quantity.units() * 2).expect("200");

    let confirmed =
        confirm_exit(signalled.clone(), &books, &WITHIN_FIVE).expect("a deep book holds the cover");

    for (at, leg) in confirmed.closing.iter().enumerate() {
        let tick = signalled.basis.terms[at].tick_size_units;
        let at_cover =
            walk(&books[at], leg.side, covered).and_then(|walked| walked.limit_price(tick));
        let at_quantity =
            walk(&books[at], leg.side, quantity).and_then(|walked| walked.limit_price(tick));
        assert_eq!(
            Some(leg.limit_price),
            at_cover,
            "leg {at}: the limit sits where the cover reaches"
        );
        assert_ne!(
            at_cover, at_quantity,
            "leg {at}: deeper than the held quantity alone"
        );
    }
}

#[test]
fn a_merit_exit_that_fails_its_floor_at_the_covered_limits_stays_open() {
    let books = closing_books(5 * RUPEE);

    let refusal = confirm_exit(covered_exit(Forced::No), &books, &WITHIN_FIVE)
        .expect_err("filling every unit at the cover's level would lose the floor");

    assert!(
        refusal.detail.contains("no longer holds"),
        "{}",
        refusal.detail
    );
}

#[test]
fn a_forced_exit_never_waits_for_its_cover_and_keeps_the_held_quantitys_limits() {
    let feed = crate::box_arbitrage::execution::synthetic::closing_book();
    let thin_books: [Depth; BOX_LEGS] = std::array::from_fn(|at| feed[at].depth);
    assert!(
        confirm_exit(covered_exit(Forced::Drain), &thin_books, &WITHIN_FIVE).is_ok(),
        "a drain goes out whatever the book holds"
    );

    let books = closing_books(RUPEE / 20);
    let signalled = covered_exit(Forced::Drain);
    let quantity = signalled.basis.position.quantity;
    let drained =
        confirm_exit(signalled.clone(), &books, &WITHIN_FIVE).expect("a forced exit goes");
    for (at, leg) in drained.closing.iter().enumerate() {
        let tick = signalled.basis.terms[at].tick_size_units;
        assert_eq!(
            Some(leg.limit_price),
            walk(&books[at], leg.side, quantity).and_then(|walked| walked.limit_price(tick)),
            "leg {at}: the cover is a merit exit's rule"
        );
    }
}

fn extended(five: [DepthSide; DEPTH_LEVELS], step_units: i64) -> DeepLevels {
    let last = five
        .iter()
        .rev()
        .find(|level| level.is_available())
        .and_then(|level| level.price_units)
        .expect("the quote shows the side");
    std::array::from_fn(|level| match level.checked_sub(DEPTH_LEVELS) {
        None => five[level],
        Some(past) => DepthSide {
            price_units: Some(last + step_units * (past as i64 + 1)),
            quantity: 60,
            orders: 1,
        },
    })
}

fn twenty_levels(depth: &Depth, step_units: i64) -> DeepQuote {
    DeepQuote {
        at: 0,
        security_id: 0,
        bids: extended(depth.map(|level| level.bid), -step_units),
        asks: extended(depth.map(|level| level.ask), step_units),
        live: true,
        revision: 1,
        age_us: Some(0),
    }
}

fn agreeing(books: &[Depth; BOX_LEGS], step_units: i64) -> super::super::cover::Deeper {
    std::array::from_fn(|at| Some(twenty_levels(&books[at], step_units)))
}

#[test]
fn a_covered_merit_exit_walks_past_five_levels_on_an_agreeing_twenty_level_book() {
    let feed = crate::box_arbitrage::execution::synthetic::closing_book();
    let books: [Depth; BOX_LEGS] = std::array::from_fn(|at| feed[at].depth);
    let deeper = agreeing(&books, RUPEE / 20);
    let signalled = covered_exit(Forced::No);
    let covered = crate::common::money::Quantity::from_units(200).expect("200");

    let confirmed = confirm_exit(signalled.clone(), &books, &deeper)
        .expect("the twenty levels hold twice the 100 held where the five do not");

    for (at, leg) in confirmed.closing.iter().enumerate() {
        let tick = signalled.basis.terms[at].tick_size_units;
        assert!(walk(&books[at], leg.side, covered).is_none(), "leg {at}");
        let levels = ladder(&books[at], deeper[at].as_ref(), leg.side);
        assert_eq!(
            Some(leg.limit_price),
            walk_resting(&levels, leg.side, covered).and_then(|walked| walked.limit_price(tick)),
            "leg {at}: the limit sits where the cover reaches on the twenty levels"
        );
    }
}

#[test]
fn a_drain_too_big_for_five_levels_walks_an_agreeing_twenty_level_book() {
    let mut books = feed_books();
    books[UPPER_CALL] = thin(books[UPPER_CALL]);
    let deeper = agreeing(&books, RUPEE / 20);
    let signalled = exit_on_feed(Forced::Drain);
    let quantity = signalled.basis.position.quantity;
    let side = signalled.closing[UPPER_CALL].side;

    let drained = confirm_exit(signalled.clone(), &books, &deeper).expect("a drain goes");

    let levels = ladder(&books[UPPER_CALL], deeper[UPPER_CALL].as_ref(), side);
    let tick = signalled.basis.terms[UPPER_CALL].tick_size_units;
    let walked = walk_resting(&levels, side, quantity)
        .and_then(|walked| walked.limit_price(tick))
        .expect("the twenty levels hold the quantity");
    assert_eq!(drained.closing[UPPER_CALL].limit_price, walked);
    assert_ne!(
        Some(walked),
        deepest(&ladder(&books[UPPER_CALL], None, side)),
        "past the deepest of five"
    );
}

#[test]
fn an_unwind_larger_than_five_levels_walks_an_agreeing_twenty_level_book() {
    let books = feed_books();
    let deeper = agreeing(&books, RUPEE);
    let order = unwinding(selling(150, 106));

    let within_five = confirm_unwind(order.clone(), &books, &WITHIN_FIVE);
    let repriced = confirm_unwind(order, &books, &deeper);

    assert_eq!(
        within_five.legs[UPPER_CALL].limit.map(Price::units),
        Some(99 * RUPEE),
        "five levels cannot hold 150, so it crosses to their deepest bid"
    );
    assert_eq!(
        repriced.legs[UPPER_CALL].limit.map(Price::units),
        Some(98 * RUPEE),
        "the twenty levels hold 150 one level past the five"
    );
    assert_eq!(repriced.legs[UPPER_CALL].depth, books[UPPER_CALL]);
}
