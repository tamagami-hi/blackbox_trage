use super::*;
use crate::box_arbitrage::execution::orders::RetryBasis;
use crate::box_arbitrage::execution::share::UnconfirmedBox;
use crate::box_arbitrage::watcher::support::{Ladder, quoted_legs, snapshot_with};

use crate::common::money::Money;
use crate::market_data::snapshot::EvaluationSnapshot;

const NOW: i64 = 1_790_000_000_000;

fn quoted(snapshot: &EvaluationSnapshot) -> crate::box_arbitrage::margin::poll::QuotedLegs {
    quoted_legs(snapshot, NOW)
}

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
        entry_gate: Money::from_rupees(900),
        card: crate::common::fees::DHAN_NSE_OPTIONS,
        tick_units: 5_000,
        opened_at_ms: 0,
        rewinding: false,
        awaiting_retry: false,
        retries: 0,
        retry_paused_until_ms: None,
    }
}

#[test]
fn nothing_is_asked_while_the_box_holds_more_than_the_poll_share() {
    let mut unconfirmed = Unconfirmed::default();
    assert!(
        unconfirmed
            .assess(&quoted(&book(351)), &[waiting()], SHARES, NOW)
            .is_empty()
    );
    assert!(
        unconfirmed
            .assess(&quoted(&book(352)), &[waiting()], SHARES, NOW)
            .is_empty(),
        "₹900 left is above 80%"
    );
}

#[test]
fn the_legs_are_read_once_when_the_net_falls_to_the_poll_share_and_again_on_the_next_fall() {
    let mut unconfirmed = Unconfirmed::default();
    let intent: Arc<str> = Arc::from("2026-09-23-000001");

    assert_eq!(
        unconfirmed.assess(&quoted(&book(353)), &[waiting()], SHARES, NOW),
        vec![Settling::Verify(Arc::clone(&intent))],
        "₹800 left is 80%"
    );
    assert!(
        unconfirmed
            .assess(&quoted(&book(354)), &[waiting()], SHARES, NOW)
            .is_empty(),
        "a threshold is crossed once; no timer repeats the read"
    );
    assert!(
        unconfirmed
            .assess(&quoted(&book(351)), &[waiting()], SHARES, NOW)
            .is_empty()
    );
    assert_eq!(
        unconfirmed.assess(&quoted(&book(353)), &[waiting()], SHARES, NOW),
        vec![Settling::Verify(intent)],
        "recovering and falling again is a new crossing"
    );
}

#[test]
fn the_box_is_rewound_once_when_the_net_falls_to_the_rewind_share() {
    let mut unconfirmed = Unconfirmed::default();
    let intent: Arc<str> = Arc::from("2026-09-23-000001");
    assert_eq!(
        unconfirmed.assess(&quoted(&book(360)), &[waiting()], SHARES, NOW),
        vec![Settling::Rewind(
            Arc::clone(&intent),
            RewindReason::RewindShare {
                net: Money::from_rupees(100)
            }
        )],
        "₹100 left is 10%"
    );
    assert!(
        unconfirmed
            .assess(&quoted(&book(365)), &[waiting()], SHARES, NOW)
            .is_empty()
    );

    let mut rewinding = waiting();
    rewinding.rewinding = true;
    let mut fresh = Unconfirmed::default();
    assert!(
        fresh
            .assess(&quoted(&book(365)), &[rewinding], SHARES, NOW)
            .is_empty(),
        "a box the executioner is already rewinding is left to it"
    );
}

#[test]
fn a_rewind_that_could_not_be_sent_is_asked_for_again() {
    let mut unconfirmed = Unconfirmed::default();
    let first = unconfirmed.assess(&quoted(&book(360)), &[waiting()], SHARES, NOW);
    unconfirmed.unsent(&first[0]);
    assert_eq!(
        unconfirmed.assess(&quoted(&book(360)), &[waiting()], SHARES, NOW),
        first
    );
}

#[test]
fn a_box_whose_legs_cannot_be_priced_is_left_alone() {
    let mut unconfirmed = Unconfirmed::default();
    let mut elsewhere = waiting();
    elsewhere.security_ids = [70, 71, 72, 73];
    assert!(
        unconfirmed
            .assess(&quoted(&book(360)), &[elsewhere], SHARES, NOW)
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
fn a_box_whose_retries_are_spent_asks_for_a_re_quote_and_the_feed_never_prices_it() {
    for feed in [deep_book(99), deep_book(97)] {
        let mut unconfirmed = Unconfirmed::default();
        let decided = unconfirmed.assess(&quoted(&feed), &[short_of_seventy()], SHARES, NOW);

        let [Settling::Retry(order)] = decided.as_slice() else {
            panic!("a box out of retries asks for a fresh Dhan quote: {decided:?}");
        };
        assert_eq!(order.attempt, 1);
        assert!(
            order.legs.iter().all(Option::is_none),
            "no limit is walked on the feed; the quote prices every leg still needed"
        );
        assert_eq!(order.basis, RetryBasis::Asked);
        assert_eq!(
            (order.check.retry_percent, order.check.floor_percent),
            (SHARES.retry_percent, SHARES.rewind_percent)
        );
        assert!(
            unconfirmed
                .assess(&quoted(&feed), &[short_of_seventy()], SHARES, NOW)
                .is_empty(),
            "one request per attempt"
        );
    }

    let mut elsewhere = short_of_seventy();
    elsewhere.security_ids = [70, 71, 72, 73];
    assert!(
        matches!(
            Unconfirmed::default()
                .assess(&quoted(&deep_book(99)), &[elsewhere], SHARES, NOW)
                .as_slice(),
            [Settling::Retry(_)]
        ),
        "a box the feed does not carry is still re-quoted, never rewound for the feed's sake"
    );
}

const NOTHING: crate::common::money::Rate = crate::common::money::Rate::new(0, 1);

fn free() -> crate::common::fees::RateCard {
    crate::common::fees::RateCard {
        brokerage_per_order: Money::ZERO,
        sell_securities_transaction_tax: NOTHING,
        exchange_transaction: NOTHING,
        investor_protection_fund: NOTHING,
        securities_board: NOTHING,
        buy_stamp_duty: NOTHING,
        goods_and_services_tax: NOTHING,
        ..crate::common::fees::DHAN_NSE_OPTIONS
    }
}

const FAIL_SAFE_SHARES: Shares = Shares {
    retry_percent: 95,
    ..SHARES
};

fn moved(lower_call_bid: i64, upper_put_ask: i64) -> EvaluationSnapshot {
    snapshot_with(2, 100, &|at| {
        if at == 0 {
            Ladder {
                call_bid: lower_call_bid,
                call_ask: lower_call_bid + 1,
                put_bid: 103,
                put_ask: 104,
            }
        } else {
            Ladder {
                call_bid: 99,
                call_ask: 100,
                put_bid: upper_put_ask - 1,
                put_ask: upper_put_ask,
            }
        }
    })
}

fn falling(lower_call_bid: i64) -> EvaluationSnapshot {
    moved(lower_call_bid, 332)
}

fn holding(lower_call_bid: i64) -> EvaluationSnapshot {
    moved(lower_call_bid, 331)
}

fn bought_the_lower_call() -> UnconfirmedBox {
    let mut held = UnconfirmedBox {
        card: free(),
        ..waiting()
    };
    held.filled_units[0] = 100;
    held.turnover[0] = Money::from_rupees(35_100);
    held
}

fn fail_safe(loss_rupees: i64) -> Settling {
    Settling::Rewind(
        Arc::from("2026-09-23-000001"),
        RewindReason::FailSafe {
            loss: Money::from_rupees(loss_rupees),
            expected_net: Money::from_rupees(1_000),
            on: PricedOn::Quote,
        },
    )
}

#[test]
fn the_fail_safe_rewinds_once_unwinding_the_filled_legs_would_lose_more_than_the_expected_net() {
    let mut unconfirmed = Unconfirmed::default();
    let working = bought_the_lower_call();
    assert!(
        unconfirmed
            .assess(
                &quoted(&falling(341)),
                std::slice::from_ref(&working),
                FAIL_SAFE_SHARES,
                NOW
            )
            .is_empty(),
        "bought at 351 and sold back at 341 loses ₹1,000, the expected net itself, which is not more"
    );
    assert_eq!(
        unconfirmed.assess(
            &quoted(&falling(340)),
            std::slice::from_ref(&working),
            FAIL_SAFE_SHARES,
            NOW
        ),
        vec![fail_safe(1_100)],
        "₹1,100 is more than the ₹1,000 the box was expected to net"
    );
    assert!(
        unconfirmed
            .assess(
                &quoted(&falling(300)),
                std::slice::from_ref(&working),
                FAIL_SAFE_SHARES,
                NOW
            )
            .is_empty(),
        "the rewind is asked for once"
    );
}

#[test]
fn the_fail_safe_keeps_watching_a_box_whose_retry_is_already_asked_for() {
    let mut unconfirmed = Unconfirmed::default();
    let awaiting = UnconfirmedBox {
        awaiting_retry: true,
        ..bought_the_lower_call()
    };
    let first = unconfirmed.assess(
        &quoted(&falling(345)),
        std::slice::from_ref(&awaiting),
        FAIL_SAFE_SHARES,
        NOW,
    );
    assert!(
        matches!(first.as_slice(), [Settling::Retry(order)] if order.attempt == 1),
        "a ₹600 loss is inside the limit, so the missing legs are retried: {first:?}"
    );
    assert_eq!(
        unconfirmed.assess(
            &quoted(&falling(340)),
            std::slice::from_ref(&awaiting),
            FAIL_SAFE_SHARES,
            NOW
        ),
        vec![fail_safe(1_100)],
        "the retry is on its way, and the fail-safe still trips on the next pass"
    );
}

#[test]
fn a_quote_taken_before_the_entry_began_decides_nothing() {
    let mut unconfirmed = Unconfirmed::default();
    let entered_later = UnconfirmedBox {
        opened_at_ms: NOW + 1,
        ..bought_the_lower_call()
    };
    assert!(
        unconfirmed
            .assess(
                &quoted(&falling(300)),
                &[entered_later],
                FAIL_SAFE_SHARES,
                NOW
            )
            .is_empty(),
        "a ₹5,100 fall in a quote older than the entry is not read as a loss"
    );
}

#[test]
fn the_fail_safe_yields_to_a_box_that_can_still_be_finished_above_the_gate() {
    let mut unconfirmed = Unconfirmed::default();
    assert!(
        unconfirmed
            .assess(
                &quoted(&holding(340)),
                &[bought_the_lower_call()],
                SHARES,
                NOW
            )
            .is_empty(),
        "unwinding the K1 call would lose ₹1,100, but the three legs still needed quote at their \
         entry prices, so finishing locks the whole ₹1,000"
    );
    assert_eq!(
        unconfirmed.assess(
            &quoted(&falling(340)),
            &[bought_the_lower_call()],
            FAIL_SAFE_SHARES,
            NOW
        ),
        vec![fail_safe(1_100)],
        "once finishing no longer clears the retry share, the loss rewinds"
    );
}

#[test]
fn the_charges_paid_and_the_unwinds_charges_count_toward_the_limit() {
    let priced = UnconfirmedBox {
        card: crate::common::fees::DHAN_NSE_OPTIONS,
        ..bought_the_lower_call()
    };
    let mut free_of_charges = Unconfirmed::default();
    assert!(
        free_of_charges
            .assess(
                &quoted(&falling(342)),
                &[bought_the_lower_call()],
                FAIL_SAFE_SHARES,
                NOW
            )
            .is_empty(),
        "₹900 lost on the price alone is inside the limit"
    );
    let mut charged = Unconfirmed::default();
    let decided = charged.assess(&quoted(&falling(342)), &[priced], FAIL_SAFE_SHARES, NOW);
    let [
        Settling::Rewind(
            _,
            RewindReason::FailSafe {
                loss, expected_net, ..
            },
        ),
    ] = decided.as_slice()
    else {
        panic!("the ₹900 and the charges both ways pass ₹1,000: {decided:?}");
    };
    assert!(*loss > *expected_net);
    assert!(*loss > Money::from_rupees(900));
}

fn paused_until(until_ms: i64) -> UnconfirmedBox {
    UnconfirmedBox {
        retry_paused_until_ms: Some(until_ms),
        ..short_of_seventy()
    }
}

#[test]
fn a_retry_held_by_a_quote_pause_waits_it_out_and_is_asked_for_again_once() {
    let mut unconfirmed = Unconfirmed::default();
    let asked = unconfirmed.assess(&quoted(&deep_book(99)), &[short_of_seventy()], SHARES, NOW);
    assert!(matches!(asked.as_slice(), [Settling::Retry(_)]));

    let until = NOW + 5_000;
    assert!(
        unconfirmed
            .assess(
                &quoted(&deep_book(99)),
                &[paused_until(until)],
                SHARES,
                until - 1_000
            )
            .is_empty(),
        "Dhan's quote is paused, so the retry waits rather than rewinding"
    );
    let again = unconfirmed.assess(
        &quoted(&deep_book(99)),
        &[paused_until(until)],
        SHARES,
        until,
    );
    let [Settling::Retry(order)] = again.as_slice() else {
        panic!("once the pause is over the same round is asked for again: {again:?}");
    };
    assert_eq!(order.attempt, 1);
    assert!(
        unconfirmed
            .assess(
                &quoted(&deep_book(99)),
                &[paused_until(until)],
                SHARES,
                until + 1_000
            )
            .is_empty(),
        "and only once"
    );
}

#[test]
fn the_fail_safe_keeps_watching_a_retry_that_waits_out_a_pause() {
    let mut unconfirmed = Unconfirmed::default();
    let waiting_out = UnconfirmedBox {
        retry_paused_until_ms: Some(NOW + 5_000),
        awaiting_retry: true,
        ..bought_the_lower_call()
    };
    assert_eq!(
        unconfirmed.assess(
            &quoted(&falling(340)),
            &[waiting_out],
            FAIL_SAFE_SHARES,
            NOW
        ),
        vec![fail_safe(1_100)],
        "the pause holds the retry back, not the rewind"
    );
}
