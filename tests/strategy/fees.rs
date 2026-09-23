use super::*;
use crate::strategy::money::format_rupees;

#[test]
fn the_version_is_derived_from_the_rates_and_moves_when_any_of_them_does() {
    let published = RateCard::of(&PUBLISHED_TARIFFS);
    assert_eq!(published.version, DHAN_NSE_OPTIONS.version);

    let fields: [fn(&mut Tariffs); 7] = [
        |t| t.brokerage_per_order_paise += 1,
        |t| t.sell_securities_transaction_tax += 1,
        |t| t.exchange_transaction += 1,
        |t| t.investor_protection_fund += 1,
        |t| t.securities_board += 1,
        |t| t.buy_stamp_duty += 1,
        |t| t.goods_and_services_tax += 1,
    ];
    for (at, nudge) in fields.into_iter().enumerate() {
        let mut moved = PUBLISHED_TARIFFS;
        nudge(&mut moved);
        assert_ne!(
            RateCard::of(&moved).version,
            published.version,
            "field {at} changed the rates without changing the version, so a journal \
             record would claim a card it was not priced with"
        );
    }
}

#[test]
fn the_published_stt_is_the_finance_act_2026_rate_and_not_either_older_one() {
    // 0.0625% until 2024-09-30, 0.10% until 2026-03-31, 0.15% from 2026-04-01.
    // A card carrying an older rate under-prices every short leg.
    assert_eq!(PUBLISHED_TARIFFS.sell_securities_transaction_tax, 150_000);

    let sold = LegCharges::of(&DHAN_NSE_OPTIONS, Side::Sell, Money::from_rupees(100_000))
        .expect("the leg prices");
    assert_eq!(format_rupees(sold.securities_transaction_tax), "150.00");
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

    assert_eq!(format_rupees(sell.securities_transaction_tax), "15.00");
    assert_eq!(format_rupees(sell.stamp_duty), "0.00");
    assert_eq!(format_rupees(sell.total), "42.80");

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
        "16.00",
        "15.54 rounds to the nearest rupee rather than staying in paise"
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
