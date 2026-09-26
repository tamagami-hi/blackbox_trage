use super::*;
use crate::box_arbitrage::execution::share::UnconfirmedBox;
use crate::box_arbitrage::watcher::support::{Ladder, snapshot_with};
use crate::common::money::Money;

const SHARES: Shares = Shares {
    retry_percent: 90,
    poll_percent: 80,
    rewind_percent: 10,
};

fn book(lower_call_ask: i64) -> EvaluationSnapshot {
    snapshot_with(2, 1, &|at| {
        if at == 0 {
            Ladder {
                call_bid: 350,
                call_ask: lower_call_ask,
                put_bid: 103,
                put_ask: 104,
            }
        } else {
            Ladder {
                call_bid: 99,
                call_ask: 100,
                put_bid: 330,
                put_ask: 331,
            }
        }
    })
}

fn waiting() -> UnconfirmedBox {
    UnconfirmedBox {
        intent: Arc::from("2026-09-23-000001"),
        security_ids: [0, 2, 3, 1],
        sides: [Side::Buy, Side::Sell, Side::Buy, Side::Sell],
        quantity_units: 100,
        filled_units: [0; BOX_LEGS],
        turnover: [Money::ZERO; BOX_LEGS],
        reference_turnover: [
            Money::from_rupees(35_100),
            Money::from_rupees(9_900),
            Money::from_rupees(33_100),
            Money::from_rupees(10_300),
        ],
        expected_net: Money::from_rupees(1_000),
        rewinding: false,
        awaiting_retry: false,
        retries: 0,
    }
}

#[test]
fn nothing_is_asked_while_the_box_holds_more_than_the_poll_share() {
    let mut unconfirmed = Unconfirmed::default();
    assert!(
        unconfirmed
            .assess(&book(351), &[waiting()], SHARES)
            .is_empty()
    );
    assert!(
        unconfirmed
            .assess(&book(352), &[waiting()], SHARES)
            .is_empty(),
        "₹900 left is above 80%"
    );
}

#[test]
fn the_legs_are_read_once_when_the_net_falls_to_the_poll_share_and_again_on_the_next_fall() {
    let mut unconfirmed = Unconfirmed::default();
    let intent: Arc<str> = Arc::from("2026-09-23-000001");

    assert_eq!(
        unconfirmed.assess(&book(353), &[waiting()], SHARES),
        vec![Settling::Verify(Arc::clone(&intent))],
        "₹800 left is 80%"
    );
    assert!(
        unconfirmed
            .assess(&book(354), &[waiting()], SHARES)
            .is_empty(),
        "a threshold is crossed once; no timer repeats the read"
    );
    assert!(
        unconfirmed
            .assess(&book(351), &[waiting()], SHARES)
            .is_empty()
    );
    assert_eq!(
        unconfirmed.assess(&book(353), &[waiting()], SHARES),
        vec![Settling::Verify(intent)],
        "recovering and falling again is a new crossing"
    );
}

#[test]
fn the_box_is_rewound_once_when_the_net_falls_to_the_rewind_share() {
    let mut unconfirmed = Unconfirmed::default();
    let intent: Arc<str> = Arc::from("2026-09-23-000001");
    assert_eq!(
        unconfirmed.assess(&book(360), &[waiting()], SHARES),
        vec![Settling::Rewind(Arc::clone(&intent))],
        "₹100 left is 10%"
    );
    assert!(
        unconfirmed
            .assess(&book(365), &[waiting()], SHARES)
            .is_empty()
    );

    let mut rewinding = waiting();
    rewinding.rewinding = true;
    let mut fresh = Unconfirmed::default();
    assert!(
        fresh.assess(&book(365), &[rewinding], SHARES).is_empty(),
        "a box the executioner is already rewinding is left to it"
    );
}

#[test]
fn a_rewind_that_could_not_be_sent_is_asked_for_again() {
    let mut unconfirmed = Unconfirmed::default();
    let first = unconfirmed.assess(&book(360), &[waiting()], SHARES);
    unconfirmed.unsent(&first[0]);
    assert_eq!(unconfirmed.assess(&book(360), &[waiting()], SHARES), first);
}

#[test]
fn a_box_whose_legs_cannot_be_priced_is_left_alone() {
    let mut unconfirmed = Unconfirmed::default();
    let mut elsewhere = waiting();
    elsewhere.security_ids = [70, 71, 72, 73];
    assert!(
        unconfirmed
            .assess(&book(360), &[elsewhere], SHARES)
            .is_empty()
    );
}

fn deep_book(upper_call_bid: i64) -> EvaluationSnapshot {
    snapshot_with(2, 100, &|at| {
        if at == 0 {
            Ladder {
                call_bid: 350,
                call_ask: 351,
                put_bid: 103,
                put_ask: 104,
            }
        } else {
            Ladder {
                call_bid: upper_call_bid,
                call_ask: upper_call_bid + 1,
                put_bid: 330,
                put_ask: 331,
            }
        }
    })
}

fn short_of_seventy() -> UnconfirmedBox {
    UnconfirmedBox {
        filled_units: [100, 30, 100, 100],
        turnover: [
            Money::from_rupees(35_100),
            Money::from_rupees(30 * 99),
            Money::from_rupees(33_100),
            Money::from_rupees(10_300),
        ],
        awaiting_retry: true,
        ..waiting()
    }
}

#[test]
fn a_short_box_still_holding_the_retry_share_is_retried_at_a_fresh_walked_limit() {
    let mut unconfirmed = Unconfirmed::default();
    let decided = unconfirmed.assess(&deep_book(99), &[short_of_seventy()], SHARES);

    let [Settling::Retry(order)] = decided.as_slice() else {
        panic!("₹1,000 of ₹1,000 still holds 90%, so it retries: {decided:?}");
    };
    assert_eq!(order.attempt, 1);
    let legs: Vec<usize> = (0..BOX_LEGS)
        .filter(|at| order.legs[*at].is_some())
        .collect();
    assert_eq!(
        legs,
        vec![1],
        "only the leg that could not fill is placed again"
    );
    let fresh = order.legs[1].expect("the short leg is priced");
    assert_eq!(fresh.limit.units(), 99 * 100_000);
    assert_eq!(fresh.tick_units, 5_000);

    assert!(
        unconfirmed
            .assess(&deep_book(99), &[short_of_seventy()], SHARES)
            .is_empty(),
        "one decision per attempt"
    );
}

#[test]
fn a_short_box_that_no_longer_holds_the_retry_share_is_rewound() {
    let mut unconfirmed = Unconfirmed::default();
    assert_eq!(
        unconfirmed.assess(&deep_book(97), &[short_of_seventy()], SHARES),
        vec![Settling::Rewind(Arc::from("2026-09-23-000001"))],
        "70 sold ₹2 lower costs ₹140, leaving ₹860, under 90% of ₹1,000"
    );
}

#[test]
fn a_short_box_whose_leg_cannot_be_priced_is_rewound_rather_than_retried_blind() {
    let mut unconfirmed = Unconfirmed::default();
    let mut elsewhere = short_of_seventy();
    elsewhere.security_ids = [70, 71, 72, 73];
    assert_eq!(
        unconfirmed.assess(&deep_book(99), &[elsewhere], SHARES),
        vec![Settling::Rewind(Arc::from("2026-09-23-000001"))]
    );
}
