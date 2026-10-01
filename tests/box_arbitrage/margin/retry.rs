use super::*;
use crate::box_arbitrage::execution::orders::{EntryOrder, RetryCheck};
use crate::box_arbitrage::execution::rewind::{PricedOn, RewindReason};
use crate::box_arbitrage::execution::share::UnconfirmedBox;
use crate::box_arbitrage::execution::synthetic::entry_book;
use crate::box_arbitrage::execution::walkthrough::order;
use crate::common::depth::Side;
use crate::common::money::PRICE_UNITS_PER_RUPEE;

const RUPEE: i64 = PRICE_UNITS_PER_RUPEE as i64;
const LOWER_CALL: usize = 0;
const UPPER_CALL: usize = 1;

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
        tick_units: placed.quoting.tick_size_units,
        opened_at_ms: 0,
        rewinding: false,
        awaiting_retry: true,
        retries: 0,
        retry_paused_until_ms: None,
    }
}

fn retry_on(placed: &EntryOrder, retry_percent: u32, floor_percent: u32) -> RetryOrder {
    let held = waiting_on_upper_call(placed);
    RetryOrder {
        intent: Arc::clone(&held.intent),
        attempt: 1,
        legs: [None; BOX_LEGS],
        check: RetryCheck {
            held,
            retry_percent,
            floor_percent,
        },
        basis: RetryBasis::Asked,
    }
}

fn retried(decided: &Command) -> Option<(RetryBasis, Option<RetryLeg>)> {
    match decided {
        Command::Retry(order) => Some((order.basis, order.legs[UPPER_CALL])),
        _ => None,
    }
}

fn rewound_because(decided: &Command) -> Option<RewindReason> {
    match decided {
        Command::Rewind(_, reason) => Some(*reason),
        _ => None,
    }
}

#[test]
fn at_a_re_quote_whose_box_still_clears_the_gate_it_is_tried_again_at_dhans_prices() {
    let placed = placed();
    let books = books();

    let decided = confirm_retry(retry_on(&placed, 95, 50), &books);

    let Some((RetryBasis::GateHolds { net }, Some(leg))) = retried(&decided) else {
        panic!("at the entry's own book the box nets its gate exactly: {decided:?}");
    };
    assert_eq!(net, placed.proposal.expected_net);
    assert_eq!(leg.limit, placed.proposal.legs[UPPER_CALL].limit);
    assert_eq!(leg.depth, books[UPPER_CALL]);
}

#[test]
fn a_box_whose_gate_has_gone_finishes_when_that_beats_unwinding_and_holds_the_floor() {
    let placed = placed();
    let mut lower = books();
    lower[UPPER_CALL] = shifted(lower[UPPER_CALL], Side::Sell, -1);

    let decided = confirm_retry(retry_on(&placed, 50, 40), &lower);

    let Some((RetryBasis::Finishing { net, unwinding }, Some(leg))) = retried(&decided) else {
        panic!("₹100 under its gate, finishing still beats unwinding: {decided:?}");
    };
    let expected = placed.proposal.expected_net;
    assert_eq!(
        net,
        expected.sub(Money::from_rupees(100)).expect("no overflow")
    );
    assert!(
        net >= unwinding,
        "finishing nets {net:?}, unwinding leaves {unwinding:?}"
    );
    assert_eq!(
        leg.depth, lower[UPPER_CALL],
        "the finishing cycle prices at the fresh quote"
    );
}

#[test]
fn a_box_whose_gate_has_gone_and_that_cannot_hold_the_floor_is_rewound() {
    let placed = placed();
    let mut lower = books();
    lower[UPPER_CALL] = shifted(lower[UPPER_CALL], Side::Sell, -1);

    let decided = confirm_retry(retry_on(&placed, 50, 99), &lower);

    let expected = placed.proposal.expected_net;
    assert_eq!(
        rewound_because(&decided),
        Some(RewindReason::Disappeared {
            net: expected.sub(Money::from_rupees(100)).expect("no overflow"),
            on: PricedOn::Quote,
        }),
        "₹100 under the gate is under 99% of the expected net too"
    );
}

#[test]
fn a_box_that_unwinding_would_leave_better_off_is_rewound() {
    let placed = placed();
    let mut moved = books();
    moved[UPPER_CALL] = shifted(moved[UPPER_CALL], Side::Sell, -1);
    moved[LOWER_CALL] = shifted(moved[LOWER_CALL], Side::Sell, 50);

    let decided = confirm_retry(retry_on(&placed, 50, 40), &moved);

    assert!(
        matches!(
            rewound_because(&decided),
            Some(RewindReason::Disappeared {
                on: PricedOn::Quote,
                ..
            })
        ),
        "the bought K1 call's bid rose ₹50, so selling the fills back beats finishing: \
         {decided:?}"
    );
}

#[test]
fn the_fail_safe_names_a_loss_past_the_expected_net_once_the_gate_has_gone() {
    let placed = placed();
    let mut collapsed = books();
    collapsed[LOWER_CALL] = shifted(collapsed[LOWER_CALL], Side::Sell, -30);
    collapsed[UPPER_CALL] = shifted(collapsed[UPPER_CALL], Side::Sell, -1);

    let decided = confirm_retry(retry_on(&placed, 50, 99), &collapsed);

    let Some(RewindReason::FailSafe {
        loss,
        expected_net,
        on: PricedOn::Quote,
    }) = rewound_because(&decided)
    else {
        panic!("the bought lower call's bid fell ₹30 at Dhan: {decided:?}");
    };
    assert_eq!(expected_net, placed.proposal.expected_net);
    assert!(loss > expected_net);
}

#[test]
fn the_fail_safe_never_rewinds_a_box_that_can_still_be_finished_above_the_gate() {
    let placed = placed();
    let mut collapsed = books();
    collapsed[LOWER_CALL] = shifted(collapsed[LOWER_CALL], Side::Sell, -30);

    let decided = confirm_retry(retry_on(&placed, 50, 40), &collapsed);

    assert!(
        matches!(
            retried(&decided),
            Some((RetryBasis::GateHolds { .. }, Some(_)))
        ),
        "unwinding the fills would lose more than the box earns, but the missing leg still \
         finishes it at its gate, and a finished box keeps what it locked: {decided:?}"
    );
}

#[test]
fn a_leg_dhan_cannot_price_for_its_remaining_units_rewinds_the_box() {
    let placed = placed();
    let mut empty = books();
    empty[UPPER_CALL] = Depth::default();
    assert_eq!(
        rewound_because(&confirm_retry(retry_on(&placed, 50, 40), &empty)),
        Some(RewindReason::Unpriced(PricedOn::Quote))
    );
}
