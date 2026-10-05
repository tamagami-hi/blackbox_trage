use super::*;
use crate::box_arbitrage::execution::synthetic::entry_book;
use crate::box_arbitrage::execution::walkthrough::order;

const NOW_S: i64 = 1_791_190_000;
const UPPER_PUT: usize = 2;

fn proving(seconds: Option<u32>, ticks: Option<u32>) -> EntryOrder {
    let mut placed = order(&entry_book()).expect("the fixture prices");
    placed.execution.trade_proof_seconds = seconds;
    placed.execution.trade_proof_ticks = ticks;
    placed
}

fn traded(placed: &EntryOrder, age_s: i64, ticks_away: i64) -> [Option<Traded>; BOX_LEGS] {
    let tick = placed.quoting.tick_size_units;
    placed.proposal.legs.map(|leg| {
        Some(Traded {
            last_price_units: Some(leg.limit.units() - ticks_away * tick),
            last_trade_at_s: Some(NOW_S - age_s),
            volume: Some(4_000),
        })
    })
}

fn books() -> [Depth; BOX_LEGS] {
    entry_book().map(|leg| leg.depth)
}

#[test]
fn with_no_proof_set_nothing_is_asked_of_the_trades() {
    assert_eq!(
        unproven(&proving(None, None), &[None; BOX_LEGS], NOW_S),
        None,
        "a profile that sets no proof enters as before"
    );
}

#[test]
fn a_leg_that_has_not_traded_within_the_window_refuses_the_box() {
    let placed = proving(Some(60), None);
    assert_eq!(unproven(&placed, &traded(&placed, 30, 0), NOW_S), None);

    let mut stale = traded(&placed, 30, 0);
    stale[UPPER_PUT] = stale[UPPER_PUT].map(|trade| Traded {
        last_trade_at_s: Some(NOW_S - 120),
        ..trade
    });
    let refusal = unproven(&placed, &stale, NOW_S).expect("refused");
    assert!(
        refusal.contains("K2 PE") && refusal.contains("120s"),
        "the refusal names the leg and how long ago it traded: {refusal}"
    );
}

#[test]
fn a_leg_that_never_traded_or_was_left_out_refuses_the_box() {
    let placed = proving(Some(60), None);
    let mut never = traded(&placed, 0, 0);
    never[0] = never[0].map(|trade| Traded {
        last_trade_at_s: None,
        ..trade
    });
    assert!(unproven(&placed, &never, NOW_S).is_some());

    let mut missing = traded(&placed, 0, 0);
    missing[3] = None;
    assert!(
        unproven(&placed, &missing, NOW_S).is_some(),
        "no row for a leg proves nothing about it"
    );
}

#[test]
fn a_limit_too_far_from_the_last_trade_refuses_the_box_either_side() {
    let placed = proving(None, Some(3));
    assert_eq!(unproven(&placed, &traded(&placed, 900, 3), NOW_S), None);
    assert_eq!(unproven(&placed, &traded(&placed, 900, -3), NOW_S), None);

    let above = unproven(&placed, &traded(&placed, 900, 4), NOW_S).expect("refused");
    assert!(above.contains("4 ticks"), "{above}");
    assert!(
        unproven(&placed, &traded(&placed, 900, -4), NOW_S).is_some(),
        "a level four ticks below the last trade is as unproven as one above it"
    );
}

#[test]
fn a_refusal_holds_the_box_for_the_proof_window_only_when_one_is_set() {
    let now_ms = NOW_S * 1_000;
    let held = unproven_refusal(&proving(Some(45), Some(3)), &books(), "stale", now_ms);
    assert_eq!(held.refutation.until_ms, Some(now_ms + 45_000));
    assert!(held.detail.contains("no trade proves its levels"));

    let by_book = unproven_refusal(&proving(None, Some(3)), &books(), "far", now_ms);
    assert_eq!(
        by_book.refutation.until_ms, None,
        "with only the tick distance set, the box waits for a leg's book to move, as any refusal \
         at the quote does"
    );
}
