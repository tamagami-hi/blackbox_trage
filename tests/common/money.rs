use super::*;

#[test]
fn a_price_must_be_strictly_positive() {
    assert!(Price::from_units(1).is_some());
    assert_eq!(Price::from_units(0), None);
    assert_eq!(Price::from_units(-1), None);
}

#[test]
fn a_quantity_of_zero_lots_or_a_zero_lot_size_is_refused() {
    assert_eq!(Quantity::from_lots(0, 1), None);
    assert_eq!(Quantity::from_lots(75, 0), None);
    assert_eq!(Quantity::from_lots(75, 2).map(Quantity::units), Some(150));
    assert_eq!(Quantity::from_lots(u32::MAX, 2), None);
}

#[test]
fn a_total_is_price_units_times_quantity_units() {
    let price = Price::from_units(350 * 100_000).expect("positive");
    let quantity = Quantity::from_units(100).expect("positive");
    let total = Money::of(price, quantity).expect("representable");
    assert_eq!(total, Money::from_rupees(35_000));
}

#[test]
fn rounding_goes_half_away_from_zero_at_both_granularities() {
    let half_paise = Money::from_units(500);
    assert_eq!(
        half_paise.scaled(Rate::new(1, 1), Rounding::Paise),
        Some(Money::from_paise(1))
    );
    let negative_half_paise = Money::from_units(-500);
    assert_eq!(
        negative_half_paise.scaled(Rate::new(1, 1), Rounding::Paise),
        Some(Money::from_paise(-1))
    );
    let half_rupee = Money::from_paise(50);
    assert_eq!(
        half_rupee.scaled(Rate::new(1, 1), Rounding::Rupee),
        Some(Money::from_rupees(1))
    );
}

#[test]
fn a_rate_is_applied_to_the_exact_total_before_it_is_rounded() {
    let turnover = Money::from_rupees(10_000);
    assert_eq!(
        turnover.scaled(Rate::new(1, 1_000), Rounding::Rupee),
        Some(Money::from_rupees(10))
    );
    assert_eq!(
        turnover.scaled(Rate::new(3_503, 10_000_000), Rounding::Paise),
        Some(Money::from_paise(350))
    );
}

#[test]
fn combining_two_rates_keeps_the_sum_exact_rather_than_rounding_each() {
    let turnover = Money::from_rupees(1_100);
    let exchange = Rate::new(3_503, 10_000_000);
    let protection = Rate::new(50, 10_000_000);

    let rounded_separately = turnover
        .scaled(exchange, Rounding::Paise)
        .and_then(|head| head.add(turnover.scaled(protection, Rounding::Paise)?))
        .expect("both heads price");
    let combined_then_rounded = turnover
        .scaled(
            exchange.plus(protection).expect("rates combine"),
            Rounding::Paise,
        )
        .expect("the combined head prices");

    assert_eq!(combined_then_rounded, Money::from_paise(39));
    assert_eq!(rounded_separately, Money::from_paise(40));
}

#[test]
fn a_tick_rounds_a_buy_limit_up_and_a_sell_limit_down() {
    let price = Price::from_units(35_002_000).expect("positive");
    assert_eq!(
        price.round_up_to_tick(5_000).map(Price::units),
        Some(35_005_000)
    );
    assert_eq!(
        price.round_down_to_tick(5_000).map(Price::units),
        Some(35_000_000)
    );
}

#[test]
fn a_price_already_on_the_tick_is_left_alone() {
    let price = Price::from_units(35_005_000).expect("positive");
    assert_eq!(price.round_up_to_tick(5_000), Some(price));
    assert_eq!(price.round_down_to_tick(5_000), Some(price));
}

#[test]
fn a_sell_limit_below_one_tick_has_no_valid_price() {
    let price = Price::from_units(1_000).expect("positive");
    assert_eq!(price.round_down_to_tick(5_000), None);
    assert_eq!(price.round_up_to_tick(0), None);
}

#[test]
fn a_rupee_string_carries_two_decimals_and_a_sign() {
    assert_eq!(format_rupees(Money::from_paise(236_250)), "2362.50");
    assert_eq!(format_rupees(Money::ZERO), "0.00");
    assert_eq!(format_rupees(Money::from_rupees(-1_200)), "-1200.00");
    assert_eq!(format_rupees(Money::from_units(1)), "0.00");
    assert_eq!(format_rupees(Money::from_units(500)), "0.01");
}

#[test]
fn a_rate_string_shows_the_fraction_and_the_percentage_it_means() {
    assert_eq!(format_rate(Rate::new(1, 1_000)), "1/1000 (0.10000%)");
    assert_eq!(
        format_rate(Rate::new(3_503, 10_000_000)),
        "3503/10000000 (0.03503%)"
    );
    assert_eq!(format_rate(Rate::new(18, 100)), "18/100 (18.00000%)");
}

#[test]
fn a_sum_reports_overflow_rather_than_wrapping() {
    let huge = Money::from_units(i128::MAX);
    assert_eq!(sum([huge, Money::from_units(1)]), None);
    assert_eq!(
        sum([Money::from_rupees(1), Money::from_rupees(2)]),
        Some(Money::from_rupees(3))
    );
}

#[test]
fn rupees_for_reading_carry_the_sign_the_symbol_and_indian_grouping() {
    let rupees = |units: i128| format_inr(Money::from_units(units));
    assert_eq!(rupees(123_456_789_000), "₹12,34,567.89");
    assert_eq!(rupees(999_000_000), "₹9,990.00");
    assert_eq!(rupees(99_900_000), "₹999.00");
    assert_eq!(rupees(-45_000_000), "-₹450.00");
    assert_eq!(rupees(0), "₹0.00");
    assert_eq!(rupees(100_000_000_000_000), "₹1,00,00,00,000.00");
}
