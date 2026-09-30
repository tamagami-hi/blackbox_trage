use super::*;
use crate::box_arbitrage::execution::orders::{EntryOrder, RetryCheck};
use crate::box_arbitrage::execution::share::UnconfirmedBox;
use crate::box_arbitrage::execution::synthetic::entry_book;
use crate::box_arbitrage::execution::walkthrough::order;
use crate::common::depth::Side;
use crate::common::money::PRICE_UNITS_PER_RUPEE;

const RUPEE: i64 = PRICE_UNITS_PER_RUPEE as i64;
const LOWER_CALL: usize = 0;
const UPPER_CALL: usize = 1;
const UPPER_PUT: usize = 2;

fn placed() -> EntryOrder {
    let mut placed = order(&entry_book()).expect("the fixture prices");
    placed.budgets.entry_gate = placed.proposal.expected_net;
    placed
}

fn books() -> [Depth; BOX_LEGS] {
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
        entry_gate: placed.budgets.entry_gate,
        card: placed.card,
        rewinding: false,
        awaiting_retry: true,
        retries: 0,
        retry_paused_until_ms: None,
    }
}

fn retry_on(placed: &EntryOrder, retry_percent: u32) -> RetryOrder {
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
            retry_percent,
        },
    }
}

fn rewound_because(decided: &Command) -> Option<RewindReason> {
    match decided {
        Command::Rewind(_, reason) => Some(*reason),
        _ => None,
    }
}

#[test]
fn a_retry_goes_out_at_dhans_price_while_it_clears_the_gate_and_the_share() {
    let placed = placed();
    let books = books();

    let Command::Retry(retried) = confirm_retry(retry_on(&placed, 95), &books) else {
        panic!("at the entry's own book the box nets its gate exactly, so it is retried");
    };
    let leg = retried.legs[UPPER_CALL].expect("the short leg");
    assert_eq!(leg.limit, placed.proposal.legs[UPPER_CALL].limit);
    assert_eq!(leg.depth, books[UPPER_CALL]);
}

#[test]
fn a_retry_dhans_book_no_longer_holds_the_share_for_has_disappeared() {
    let placed = placed();
    let mut dead = books();
    dead[UPPER_CALL] = shifted(dead[UPPER_CALL], Side::Sell, -10);
    dead[UPPER_PUT] = shifted(dead[UPPER_PUT], Side::Buy, 10);
    assert!(
        matches!(
            rewound_because(&confirm_retry(retry_on(&placed, 95), &dead)),
            Some(RewindReason::Disappeared {
                on: PricedOn::Quote,
                ..
            })
        ),
        "retrying at the stale 100 is what sent ADANIENT's 19.70 five times"
    );
}

#[test]
fn a_retry_that_holds_its_share_at_dhan_but_not_the_entry_gate_is_rewound() {
    let placed = placed();
    let mut lower = books();
    lower[UPPER_CALL] = shifted(lower[UPPER_CALL], Side::Sell, -1);

    let decided = confirm_retry(retry_on(&placed, 50), &lower);

    let expected = placed.proposal.expected_net;
    assert_eq!(
        rewound_because(&decided),
        Some(RewindReason::Disappeared {
            net: expected.sub(Money::from_rupees(100)).expect("no overflow"),
            on: PricedOn::Quote,
        }),
        "100 sold ₹1 lower nets ₹100 less: over half the expected net, under its gate of all of it"
    );
}

#[test]
fn filled_legs_that_would_lose_more_than_the_expected_net_at_dhan_rewind_as_the_fail_safe() {
    let placed = placed();
    let mut collapsed = books();
    collapsed[LOWER_CALL] = shifted(collapsed[LOWER_CALL], Side::Sell, -30);

    let decided = confirm_retry(retry_on(&placed, 50), &collapsed);

    let Some(RewindReason::FailSafe {
        loss,
        expected_net,
        on: PricedOn::Quote,
    }) = rewound_because(&decided)
    else {
        panic!("the bought lower call's bid fell ₹30 at Dhan: {decided:?}");
    };
    assert_eq!(expected_net, placed.proposal.expected_net);
    assert!(
        loss > expected_net,
        "the missing leg would still complete the box, but the loss comes first"
    );
}

#[test]
fn a_leg_dhan_cannot_price_for_its_remaining_units_rewinds_the_box() {
    let placed = placed();
    let mut empty = books();
    empty[UPPER_CALL] = Depth::default();
    assert_eq!(
        rewound_because(&confirm_retry(retry_on(&placed, 50), &empty)),
        Some(RewindReason::Unpriced(PricedOn::Quote))
    );
}
