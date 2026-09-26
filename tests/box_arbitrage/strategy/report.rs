use super::*;

#[test]
fn the_operator_report_prices_every_fixture_and_the_oracle_agrees() {
    print().expect("the report prices the rate card, both fixtures and the walked box");
}

#[test]
fn the_printed_example_legs_are_a_complete_four_leg_ladder_on_one_set_of_terms() {
    let legs = example_legs();
    assert_eq!(legs.len(), BOX_LEGS);
    for leg in &legs {
        assert_eq!(leg.terms, legs[0].terms);
    }
}

#[test]
fn the_closing_legs_net_to_the_credit_they_are_asked_for() {
    for credit in [1_200_i64, 1_500, 1_800] {
        let legs = closing_legs(credit).expect("the closing fixture prices");
        let sold = legs
            .iter()
            .filter(|leg| leg.side == Side::Sell)
            .map(|leg| leg.turnover);
        let bought = legs
            .iter()
            .filter(|leg| leg.side == Side::Buy)
            .map(|leg| leg.turnover);

        let credited = crate::common::money::sum(sold)
            .and_then(|sold| sold.sub(crate::common::money::sum(bought)?))
            .expect("sums");
        assert_eq!(credited, Money::from_rupees(credit));
    }
}
