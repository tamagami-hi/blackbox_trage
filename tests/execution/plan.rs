use super::*;
use crate::execution::records::{BoxPhase, MAX_CORRELATION_CHARS, correlation, intent_id};
use crate::execution::support::{QUANTITY, SECURITY_IDS, leg_intent, long_legs, settings, units};
use crate::strategy::box_math::{BoxRequest, Direction, EntryBudgets, Role, evaluate_entry};
use crate::strategy::depth::Side;
use crate::strategy::fees::DHAN_NSE_OPTIONS;
use crate::strategy::money::Money;

fn identity() -> BoxIdentity {
    BoxIdentity {
        box_key: "TEST|2026-10-29|2400000000|2450000000|long".to_owned(),
        symbol: "TEST".to_owned(),
        expiry: "2026-10-29".to_owned(),
        lower_strike_units: units(24_000),
        upper_strike_units: units(24_500),
        security_ids: SECURITY_IDS,
    }
}

fn budgets() -> EntryBudgets {
    EntryBudgets {
        entry_slippage: Money::from_rupees(250),
        exit_slippage: Money::from_rupees(250),
        safety_buffer: Money::from_rupees(150),
        entry_gate: Money::from_rupees(1_200),
    }
}

#[test]
fn buy_first_puts_both_buys_ahead_of_both_sells_and_keeps_the_role_order() {
    let legs = long_legs();
    assert_eq!(dispatch_order(&legs, true), [0, 2, 1, 3]);
    assert_eq!(dispatch_order(&legs, false), [0, 1, 2, 3]);
}

#[test]
fn buy_first_on_a_short_box_orders_the_mirrored_sides() {
    let legs = [
        leg_intent(0, Side::Sell, 349, QUANTITY),
        leg_intent(1, Side::Buy, 101, QUANTITY),
        leg_intent(2, Side::Sell, 329, QUANTITY),
        leg_intent(3, Side::Buy, 105, QUANTITY),
    ];
    assert_eq!(dispatch_order(&legs, true), [1, 3, 0, 2]);
}

#[test]
fn a_correlation_id_fits_what_the_broker_accepts() {
    let intent = intent_id("2026-09-23", 999_999);
    for leg in 0..4 {
        for (phase, attempt) in [(BoxPhase::Entry, 0), (BoxPhase::Exit, 9)] {
            let tag = correlation(&intent, phase, attempt, leg);
            assert!(
                tag.chars().count() <= MAX_CORRELATION_CHARS,
                "{tag} is {} characters",
                tag.chars().count()
            );
            assert!(
                tag.chars()
                    .all(|letter| letter.is_ascii_alphanumeric() || letter == '-'),
                "{tag} carries a character the broker may refuse"
            );
        }
    }
}

#[test]
fn an_entry_intent_carries_the_tick_rounded_limit_and_the_reference_turnover() {
    let quotes = crate::strategy::report::example_legs();
    let request = BoxRequest {
        legs: &quotes,
        lower_strike_units: units(24_000),
        upper_strike_units: units(24_500),
        direction: Direction::Long,
        lot_multiplier: 1,
    };
    let economics =
        evaluate_entry(&request, &DHAN_NSE_OPTIONS, &budgets()).expect("the fixture prices");
    let intent = entry_intent(
        intent_id("2026-09-23", 1),
        Mode::Paper,
        &identity(),
        &economics,
        MarginHold {
            amount: Money::from_rupees(45_000),
            basis: MarginBasis::Estimated,
        },
        &settings(),
        Some(3),
    );

    assert_eq!(intent.mode, Mode::Paper);
    assert_eq!(intent.margin_basis, MarginBasis::Estimated);
    assert_eq!(intent.profile_revision, Some(3));
    assert_eq!(intent.quantity_units, economics.quantity.units());
    for (at, leg) in intent.legs.iter().enumerate() {
        assert_eq!(leg.role, Role::ORDER[at]);
        assert_eq!(leg.security_id, SECURITY_IDS[at]);
        assert_eq!(leg.quantity_units, economics.quantity.units());
        assert_eq!(leg.limit_units, economics.legs[at].limit_price.units());
        assert_eq!(
            leg.reference_turnover_units,
            economics.legs[at].summary.turnover.units()
        );
        assert_eq!(leg.limit_units % 5_000, 0);
    }
    assert_eq!(intent.debit_units, economics.debit.units());
    assert_eq!(intent.expected_net_units, economics.expected_net.units());
    assert_eq!(intent.rate_card_version, economics.rate_card_version);
}

#[test]
fn a_recorded_intent_never_carries_a_live_mode_it_was_not_given() {
    let quotes = crate::strategy::report::example_legs();
    let request = BoxRequest {
        legs: &quotes,
        lower_strike_units: units(24_000),
        upper_strike_units: units(24_500),
        direction: Direction::Short,
        lot_multiplier: 1,
    };
    let economics =
        evaluate_entry(&request, &DHAN_NSE_OPTIONS, &budgets()).expect("the fixture prices");
    let intent = entry_intent(
        intent_id("2026-09-23", 2),
        Mode::Paper,
        &identity(),
        &economics,
        MarginHold {
            amount: Money::from_rupees(45_000),
            basis: MarginBasis::Estimated,
        },
        &settings(),
        None,
    );
    assert_eq!(intent.mode, Mode::Paper);
    assert_eq!(intent.direction, Direction::Short);
}
