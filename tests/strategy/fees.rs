use super::*;
use crate::strategy::money::format_rupees;

#[test]
fn the_pinned_version_says_it_is_unverified() {
    assert_eq!(DHAN_NSE_OPTIONS.version, DHAN_NSE_OPTIONS_UNVERIFIED);
    assert!(
        DHAN_NSE_OPTIONS.version.contains("unverified"),
        "the version travels with every decision, so it must not read as authoritative"
    );
}

#[test]
fn a_buy_leg_of_one_hundred_at_one_hundred_matches_the_published_worked_example() {
    let charges = LegCharges::of(&DHAN_NSE_OPTIONS, Side::Buy, Money::from_rupees(10_000))
        .expect("the leg prices");

    assert_eq!(format_rupees(charges.brokerage), "20.00");
    assert_eq!(format_rupees(charges.securities_transaction_tax), "0.00");
    assert_eq!(format_rupees(charges.exchange_transaction), "3.55");
    assert_eq!(format_rupees(charges.securities_board), "0.01");
    assert_eq!(format_rupees(charges.stamp_duty), "0.30");
    assert_eq!(format_rupees(charges.goods_and_services_tax), "4.24");
    assert_eq!(format_rupees(charges.total), "28.10");
}

#[test]
fn the_same_sell_leg_differs_from_the_buy_leg_only_by_stt_and_stamp_duty() {
    let turnover = Money::from_rupees(10_000);
    let buy = LegCharges::of(&DHAN_NSE_OPTIONS, Side::Buy, turnover).expect("the buy prices");
    let sell = LegCharges::of(&DHAN_NSE_OPTIONS, Side::Sell, turnover).expect("the sell prices");

    assert_eq!(format_rupees(sell.securities_transaction_tax), "10.00");
    assert_eq!(format_rupees(sell.stamp_duty), "0.00");
    assert_eq!(format_rupees(sell.total), "37.80");

    assert_eq!(buy.brokerage, sell.brokerage);
    assert_eq!(buy.exchange_transaction, sell.exchange_transaction);
    assert_eq!(buy.securities_board, sell.securities_board);
    assert_eq!(buy.goods_and_services_tax, sell.goods_and_services_tax);
}

#[test]
fn stt_rounds_to_the_nearest_rupee_and_every_other_head_to_the_paise() {
    let charges = LegCharges::of(&DHAN_NSE_OPTIONS, Side::Sell, Money::from_rupees(10_360))
        .expect("the leg prices");
    assert_eq!(
        format_rupees(charges.securities_transaction_tax),
        "10.00",
        "10.36 rounds down to the rupee rather than staying in paise"
    );
    assert_eq!(format_rupees(charges.exchange_transaction), "3.68");
}

#[test]
fn gst_is_charged_on_brokerage_exchange_and_board_but_not_on_stt_or_stamp_duty() {
    let turnover = Money::from_rupees(10_000);
    let sell = LegCharges::of(&DHAN_NSE_OPTIONS, Side::Sell, turnover).expect("the sell prices");

    let base = sell
        .brokerage
        .add(sell.exchange_transaction)
        .and_then(|partial| partial.add(sell.securities_board))
        .expect("the base sums");
    let expected = base
        .scaled(DHAN_NSE_OPTIONS.goods_and_services_tax, Rounding::Paise)
        .expect("gst prices");

    assert_eq!(sell.goods_and_services_tax, expected);
    assert!(sell.securities_transaction_tax > Money::ZERO);
}

#[test]
fn a_flat_brokerage_makes_the_fee_model_non_linear_in_turnover() {
    let whole = Money::from_rupees(20_000);
    let half = Money::from_rupees(10_000);

    let one_order = LegCharges::of(&DHAN_NSE_OPTIONS, Side::Buy, whole).expect("prices");
    let two_orders = LegCharges::of(&DHAN_NSE_OPTIONS, Side::Buy, half)
        .and_then(|first| {
            let second = LegCharges::of(&DHAN_NSE_OPTIONS, Side::Buy, half)?;
            first.total.add(second.total)
        })
        .expect("prices");

    assert!(
        two_orders > one_order.total,
        "brokerage is charged per order, so splitting one order into two costs more; a sliced \
         order must never be priced as a single order"
    );
}

#[test]
fn a_turnover_that_overflows_a_rate_product_reports_unpriced_rather_than_wrapping() {
    let absurd = Money::from_units(i128::MAX);
    assert_eq!(LegCharges::of(&DHAN_NSE_OPTIONS, Side::Sell, absurd), None);
}
