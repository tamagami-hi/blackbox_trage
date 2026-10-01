use std::sync::Arc;

use super::*;
use crate::common::fees::DHAN_NSE_OPTIONS;
use crate::common::money::Rate;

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
        entry_gate: Money::ZERO,
        card: DHAN_NSE_OPTIONS,
        tick_units: 5_000,
        opened_at_ms: 0,
        rewinding: false,
        awaiting_retry: false,
        retries: 0,
        retry_paused_until_ms: None,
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

const NOTHING: Rate = Rate::new(0, 1);

fn brokerage_only(rupees: i64) -> RateCard {
    RateCard {
        brokerage_per_order: Money::from_rupees(rupees),
        sell_securities_transaction_tax: NOTHING,
        exchange_transaction: NOTHING,
        investor_protection_fund: NOTHING,
        securities_board: NOTHING,
        buy_stamp_duty: NOTHING,
        goods_and_services_tax: NOTHING,
        ..DHAN_NSE_OPTIONS
    }
}

fn sale_tax_only() -> RateCard {
    RateCard {
        sell_securities_transaction_tax: Rate::new(15, 10_000),
        ..brokerage_only(0)
    }
}

fn filled(held: &mut UnconfirmedBox, at: usize, units: u32, rupees_each: i64) {
    held.filled_units[at] = units;
    held.turnover[at] = Money::from_rupees(rupees_each * i64::from(units));
}

#[test]
fn a_box_with_nothing_filled_costs_nothing_to_rewind() {
    let held = long_box(1_000);
    assert_eq!(held.rewind_loss([None; BOX_LEGS]), Some(Money::ZERO));
}

#[test]
fn a_filled_buy_is_sold_back_at_the_bid_and_pays_its_charges_both_ways() {
    let mut held = long_box(1_000);
    held.card = brokerage_only(20);
    filled(&mut held, 0, 100, 351);
    assert_eq!(
        held.rewind_loss([units(349), None, None, None]),
        Some(Money::from_rupees(200 + 20 + 20)),
        "bought at 351 and sold back at 349 loses ₹200, plus ₹20 to enter and ₹20 to unwind"
    );
}

#[test]
fn a_filled_sell_is_bought_back_at_the_ask() {
    let mut held = long_box(1_000);
    held.card = brokerage_only(20);
    filled(&mut held, 1, 100, 99);
    assert_eq!(
        held.rewind_loss([None, units(101), None, None]),
        Some(Money::from_rupees(200 + 40)),
        "sold at 99 and bought back at 101 loses ₹200"
    );
}

#[test]
fn a_part_filled_leg_counts_only_the_units_that_filled() {
    let mut held = long_box(1_000);
    held.card = brokerage_only(20);
    filled(&mut held, 0, 60, 351);
    assert_eq!(
        held.rewind_loss([units(349), None, None, None]),
        Some(Money::from_rupees(60 * 2 + 40)),
        "60 filled lose ₹2 each; the 40 never bought cost nothing to rewind"
    );
}

#[test]
fn a_move_in_the_boxs_favour_is_a_negative_loss() {
    let mut held = long_box(1_000);
    held.card = brokerage_only(20);
    filled(&mut held, 0, 100, 351);
    assert_eq!(
        held.rewind_loss([units(355), None, None, None]),
        Some(Money::from_rupees(-400 + 40))
    );
}

#[test]
fn the_unwind_pays_the_charges_of_the_reversed_side() {
    let mut bought = long_box(1_000);
    bought.card = sale_tax_only();
    filled(&mut bought, 0, 100, 351);
    assert_eq!(
        bought.rewind_loss([units(349), None, None, None]),
        Some(Money::from_rupees(200 + 52)),
        "a bought leg is unwound by a sale, which pays 0.15% of 34,900: ₹52 to the rupee"
    );

    let mut sold = long_box(1_000);
    sold.card = sale_tax_only();
    filled(&mut sold, 1, 100, 99);
    assert_eq!(
        sold.rewind_loss([None, units(101), None, None]),
        Some(Money::from_rupees(200 + 15)),
        "a sold leg paid 0.15% of 9,900 on entry, ₹15, and its buy-back pays none"
    );
}

#[test]
fn a_filled_leg_with_no_price_to_leave_on_leaves_the_loss_unknown() {
    let mut held = long_box(1_000);
    filled(&mut held, 0, 100, 351);
    assert_eq!(
        held.rewind_loss([None, units(99), units(329), units(105)]),
        None
    );
}

#[test]
fn a_retry_floor_needs_both_the_entry_gate_and_the_retry_share() {
    let gated = UnconfirmedBox {
        entry_gate: Money::from_rupees(950),
        ..long_box(1_000)
    };
    assert_eq!(
        gated.clears_retry_floor(Money::from_rupees(950), 90),
        Some(true),
        "₹950 is the gate itself and 95% of the net"
    );
    assert_eq!(
        gated.clears_retry_floor(Money::from_units(950 * RUPEE - 1), 90),
        Some(false),
        "one unit under the gate rewinds though the share holds"
    );
    assert_eq!(
        gated.clears_retry_floor(Money::from_rupees(960), 97),
        Some(false),
        "over the gate, but under a 97% share"
    );
    let unpriced = UnconfirmedBox {
        expected_net: Money::ZERO,
        ..gated
    };
    assert_eq!(
        unpriced.clears_retry_floor(Money::from_rupees(960), 90),
        None,
        "no share of a non-positive net exists"
    );
}

#[test]
fn the_fail_safe_loss_is_over_the_limit_only_when_more_than_the_expected_net() {
    let mut held = long_box(200);
    held.card = brokerage_only(0);
    filled(&mut held, 0, 100, 351);
    assert_eq!(held.loss_over_limit([units(349), None, None, None]), None);
    assert_eq!(
        held.loss_over_limit([units(348), None, None, None]),
        Some(Money::from_rupees(300))
    );
}
