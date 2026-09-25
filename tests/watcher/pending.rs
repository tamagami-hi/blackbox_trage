use super::*;
use crate::execution::share::UnconfirmedBox;
use crate::strategy::money::Money;
use crate::watcher::support::{Ladder, snapshot_with};

const SHARES: Shares = Shares {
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
