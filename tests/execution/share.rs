use std::sync::Arc;

use super::*;

const RUPEE: i128 = 100_000;

fn long_box(expected_rupees: i64) -> UnconfirmedBox {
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
        expected_net: Money::from_rupees(expected_rupees),
        rewinding: false,
        awaiting_retry: false,
        retries: 0,
    }
}

fn units(rupees: i64) -> Option<i64> {
    Some(rupees * 100_000)
}

#[test]
fn at_the_touch_it_was_priced_on_the_box_still_holds_its_whole_expected_net() {
    let held = long_box(1_000);
    let net = held
        .live_net([units(351), units(99), units(331), units(103)])
        .expect("every leg is priced");
    assert_eq!(net, Money::from_rupees(1_000));
}

#[test]
fn a_dearer_buy_or_a_cheaper_sell_takes_its_cost_out_of_the_net() {
    let held = long_box(1_000);
    let net = held
        .live_net([units(353), units(98), units(331), units(103)])
        .expect("every leg is priced");
    assert_eq!(
        net.units(),
        (1_000 - 200 - 100) * RUPEE,
        "₹2 dearer on 100 bought and ₹1 cheaper on 100 sold cost ₹300"
    );
}

#[test]
fn a_confirmed_fill_counts_at_its_own_price_and_only_the_rest_at_the_touch() {
    let mut held = long_box(1_000);
    held.filled_units[0] = 60;
    held.turnover[0] = Money::from_rupees(351 * 60);
    let net = held
        .live_net([units(361), units(99), units(331), units(103)])
        .expect("every unfilled leg is priced");
    assert_eq!(
        net.units(),
        (1_000 - 40 * 10) * RUPEE,
        "the 60 filled at ₹351 are fixed; only the 40 left pay the ₹10 move"
    );
}

#[test]
fn a_leg_with_nothing_left_needs_no_touch_and_one_that_has_units_left_does() {
    let mut held = long_box(1_000);
    held.filled_units[0] = 100;
    held.turnover[0] = Money::from_rupees(35_100);
    assert!(
        held.live_net([None, units(99), units(331), units(103)])
            .is_some()
    );
    assert_eq!(
        held.live_net([units(351), None, units(331), units(103)]),
        None
    );
}

#[test]
fn a_share_is_of_the_expected_net_and_the_line_itself_counts() {
    let expected = Money::from_rupees(1_000);
    assert_eq!(
        at_or_below(Money::from_rupees(800), expected, 80),
        Some(true)
    );
    assert_eq!(
        at_or_below(Money::from_units(800 * RUPEE + 1), expected, 80),
        Some(false)
    );
    assert_eq!(
        at_or_below(Money::from_rupees(100), expected, 10),
        Some(true)
    );
    assert_eq!(
        at_or_below(Money::from_rupees(-5), expected, 10),
        Some(true)
    );
    assert_eq!(
        at_or_below(Money::from_rupees(100), Money::ZERO, 10),
        None,
        "no share of a non-positive net exists"
    );
}

#[test]
fn a_retry_holds_while_the_net_is_at_least_its_share() {
    let expected = Money::from_rupees(1_000);
    assert_eq!(holds(Money::from_rupees(900), expected, 90), Some(true));
    assert_eq!(
        holds(Money::from_units(900 * RUPEE - 1), expected, 90),
        Some(false)
    );
    assert_eq!(holds(Money::from_rupees(900), Money::ZERO, 90), None);
}
