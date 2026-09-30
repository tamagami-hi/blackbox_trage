use super::*;
use crate::box_arbitrage::execution::orders::RetryCheck;
use crate::box_arbitrage::execution::share::UnconfirmedBox;
use crate::box_arbitrage::execution::synthetic::entry_book;
use crate::box_arbitrage::execution::walkthrough::order;
use crate::box_arbitrage::strategy::box_math::Role;
use crate::common::money::PRICE_UNITS_PER_RUPEE;

const RUPEE: i64 = PRICE_UNITS_PER_RUPEE as i64;
const REVISIONS: [u64; BOX_LEGS] = [11, 12, 13, 14];
const UPPER_CALL: usize = 1;
const UPPER_PUT: usize = 2;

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

fn waiting_on_upper_call(placed: &EntryOrder) -> UnconfirmedBox {
    let legs = &placed.proposal.legs;
    let quantity = placed.proposal.quantity.units();
    UnconfirmedBox {
        intent: Arc::from("2026-09-25-000117"),
        security_ids: placed.proposal.identity.security_ids,
        sides: legs.map(|leg| leg.side),
        quantity_units: quantity,
        filled_units: std::array::from_fn(|at| if at == UPPER_CALL { 0 } else { quantity }),
        turnover: std::array::from_fn(|at| {
            if at == UPPER_CALL {
                Money::ZERO
            } else {
                legs[at].reference_turnover
            }
        }),
        reference_turnover: legs.map(|leg| leg.reference_turnover),
        expected_net: placed.proposal.expected_net,
        card: placed.card,
        rewinding: false,
        awaiting_retry: true,
        retries: 0,
    }
}

fn retry_on(placed: &EntryOrder) -> RetryOrder {
    let held = waiting_on_upper_call(placed);
    let mut legs = [None; BOX_LEGS];
    legs[UPPER_CALL] = Some(RetryLeg {
        limit: placed.proposal.legs[UPPER_CALL].limit,
        tick_units: placed.quoting.tick_size_units,
        depth: placed.proposal.legs[UPPER_CALL].depth,
    });
    RetryOrder {
        intent: Arc::clone(&held.intent),
        attempt: 1,
        legs,
        check: RetryCheck {
            held,
            retry_percent: 95,
        },
    }
}

#[test]
fn a_retry_goes_out_at_dhans_price_while_it_still_holds_its_share() {
    let placed = feed_order();
    let books = feed_books();

    let Command::Retry(retried) = confirm_retry(retry_on(&placed), &books) else {
        panic!("the leg is still there at Dhan, so it is retried");
    };
    let leg = retried.legs[UPPER_CALL].expect("the short leg");
    assert_eq!(leg.limit, placed.proposal.legs[UPPER_CALL].limit);
    assert_eq!(leg.depth, books[UPPER_CALL]);
}

#[test]
fn a_retry_rewinds_when_dhans_book_no_longer_holds_the_share() {
    let placed = feed_order();
    let decided = confirm_retry(retry_on(&placed), &dead_upper_strike());
    assert!(
        matches!(decided, Command::Rewind(..)),
        "retrying at the stale 100 is what sent ADANIENT's 19.70 five times"
    );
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

    let repriced = confirm_unwind(order, &books);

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
    let repriced = confirm_unwind(unwinding(selling(1_000, 106)), &books);
    assert_eq!(
        repriced.legs[UPPER_CALL].limit.map(Price::units),
        Some(99 * RUPEE)
    );
}

#[test]
fn an_unwind_with_no_bid_at_dhan_keeps_the_feeds_price() {
    let mut books = feed_books();
    books[UPPER_CALL] = Depth::default();
    let repriced = confirm_unwind(unwinding(selling(50, 106)), &books);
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
    let refusal = confirm_exit(exit_on_feed(Forced::No), &feed_books())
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
    let drained = confirm_exit(exit_on_feed(Forced::Drain), &books)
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
    let confirmed = confirm_exit(signalled.clone(), &books).expect("the same book confirms it");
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

    let drained =
        confirm_exit(signalled.clone(), &books).expect("a forced exit is never held back");

    assert_eq!(drained.quotes, books, "the limits come from Dhan's quote");
    let quantity = signalled.basis.position.quantity;
    for (at, (leg, book)) in drained.closing.iter().zip(&books).enumerate() {
        let tick = signalled.basis.terms[at].tick_size_units;
        let expected = walk(book, leg.side, quantity)
            .and_then(|summary| summary.limit_price(tick))
            .or_else(|| deepest_price(book, leg.side))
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
        deepest_price(&books[UPPER_CALL], drained.closing[UPPER_CALL].side)
            .expect("a deepest level")
    );
}
