use super::*;
use crate::box_arbitrage::strategy::box_math::{
    BOX_LEGS, ClosingLeg, Direction, ExitReason, Forced, OpenBox, evaluate_exit,
};
use crate::box_arbitrage::strategy::fixtures::{
    price_units, quantity, reference_budgets, reference_exit_policy,
};
use crate::common::depth::Side;
use crate::common::money::Price;

fn gar_example_position() -> OpenBox {
    OpenBox {
        direction: Direction::Long,
        width_units: price_units(100),
        quantity: quantity(1_000),
        filled_debit: Money::from_paise(9_750_000),
        gross_edge_at_entry: Money::from_rupees(2_500),
        expected_net_at_entry: Money::from_rupees(1_750),
        entry_charges_incurred: Money::from_rupees(175),
    }
}

fn gar_example_closing() -> [ClosingLeg; BOX_LEGS] {
    let nominal = Price::from_units(price_units(100)).expect("a nominal price");
    let leg = |side, rupees, charges| ClosingLeg {
        side,
        turnover: Money::from_rupees(rupees),
        limit_price: nominal,
        charges: Money::from_rupees(charges),
    };
    [
        leg(Side::Sell, 150_000, 50),
        leg(Side::Buy, 60_000, 50),
        leg(Side::Sell, 30_000, 50),
        leg(Side::Buy, 20_500, 25),
    ]
}

#[test]
fn a_zero_rate_leaves_every_flat_threshold_exactly_as_configured() {
    let flat = reference_budgets();

    let resolved = PerUnit::default()
        .budgets(&flat, quantity(1_000))
        .expect("the budgets resolve");

    assert_eq!(resolved.entry_gate, flat.entry_gate);
    assert_eq!(resolved.safety_buffer, flat.safety_buffer);
    assert_eq!(resolved.entry_slippage, flat.entry_slippage);
    assert_eq!(resolved.exit_slippage, flat.exit_slippage);
}

#[test]
fn the_larger_of_flat_and_rate_times_quantity_wins_to_the_paisa() {
    let two_rupees = Money::from_rupees(2);
    let five_paise = Money::from_paise(5);

    assert_eq!(
        resolved(Money::from_rupees(1_200), two_rupees, quantity(1_000)),
        Some(Money::from_rupees(2_000))
    );
    assert_eq!(
        resolved(Money::from_rupees(1_200), two_rupees, quantity(500)),
        Some(Money::from_rupees(1_200))
    );
    assert_eq!(
        resolved(Money::ZERO, five_paise, quantity(75)),
        Some(Money::from_paise(375))
    );
}

#[test]
fn a_per_unit_entry_gate_rejects_the_reference_example_the_flat_gate_admits() {
    let flat = reference_budgets();
    let per_unit = PerUnit {
        entry_gate: Money::from_rupees(2),
        ..PerUnit::default()
    };
    let detected_net = Money::from_rupees(1_500);

    let resolved = per_unit
        .budgets(&flat, quantity(1_000))
        .expect("the budgets resolve");

    assert!(detected_net >= flat.entry_gate);
    assert_eq!(resolved.entry_gate, Money::from_rupees(2_000));
    assert!(detected_net < resolved.entry_gate);
}

#[test]
fn a_per_unit_exit_floor_holds_a_box_the_flat_floor_would_capture() {
    let position = gar_example_position();
    let closing = gar_example_closing();
    let flat = reference_exit_policy();
    let per_unit = PerUnit {
        minimum_exit_net: Money::from_paise(150),
        ..PerUnit::default()
    };

    let on_flat = evaluate_exit(&position, &closing, &flat, Forced::No).expect("it prices");
    let scaled = per_unit
        .exit(&flat, position.quantity)
        .expect("the policy resolves");
    let on_scaled = evaluate_exit(&position, &closing, &scaled, Forced::No).expect("it prices");

    assert_eq!(on_flat.net_pnl, Money::from_rupees(1_650));
    assert_eq!(on_flat.floor_net, Money::from_rupees(1_400));
    assert_eq!(on_flat.reason, Some(ExitReason::ProfitCapture));
    assert_eq!(scaled.minimum_exit_net, Money::from_rupees(1_500));
    assert_eq!(on_scaled.reason, None);
}
