use super::*;

use crate::control::profiles::MarginSource;

fn settings(increase: bool, decrease: bool) -> MarginSettings {
    MarginSettings {
        entered_budget_paise: 10_000_000,
        authoritative_source: MarginSource::EnteredBudget,
        increase_with_realised_profit: increase,
        decrease_with_realised_loss: decrease,
        refresh_seconds: 0,
        pad_percent: Some(100),
    }
}

fn ledger(gains: i64, losses: i64) -> Ledger {
    Ledger {
        realised_gains: Money::from_rupees(gains),
        realised_losses: Money::from_rupees(losses),
    }
}

#[test]
fn both_checkboxes_off_leaves_the_base_budget_untouched() {
    let budget = effective(&settings(false, false), ledger(5_000, 3_000), None);

    assert_eq!(budget.base, Money::from_rupees(100_000));
    assert_eq!(budget.effective, budget.base);
}

#[test]
fn each_checkbox_is_independent() {
    let raised = effective(&settings(true, false), ledger(5_000, 3_000), None);
    assert_eq!(raised.effective, Money::from_rupees(105_000));

    let lowered = effective(&settings(false, true), ledger(5_000, 3_000), None);
    assert_eq!(lowered.effective, Money::from_rupees(97_000));

    let both = effective(&settings(true, true), ledger(5_000, 3_000), None);
    assert_eq!(both.effective, Money::from_rupees(102_000));
}

#[test]
fn the_effective_budget_is_recomputed_from_totals_and_never_accumulated() {
    let first = effective(&settings(true, true), ledger(5_000, 3_000), None);
    let again = effective(&settings(true, true), ledger(5_000, 3_000), None);

    assert_eq!(
        first.effective, again.effective,
        "the same ledger totals must give the same budget however many times they are read"
    );
}

#[test]
fn losses_larger_than_the_budget_clamp_at_zero_rather_than_going_negative() {
    let budget = effective(&settings(false, true), ledger(0, 250_000), None);

    assert_eq!(budget.effective, Money::ZERO);
    assert!(budget.effective.units() >= 0);
}

#[test]
fn the_authoritative_source_selects_which_number_binds() {
    let entered = effective(&settings(false, false), Ledger::default(), None);
    assert_eq!(entered.authoritative(), Some(Money::from_rupees(100_000)));

    let mut account_first = settings(false, false);
    account_first.authoritative_source = MarginSource::AccountMargin;

    let unknown = effective(&account_first, Ledger::default(), None);
    assert_eq!(
        unknown.authoritative(),
        None,
        "an account figure nobody has observed is unknown, never the entered budget"
    );

    let observed = effective(
        &account_first,
        Ledger::default(),
        Some(Money::from_rupees(40_000)),
    );
    assert_eq!(observed.authoritative(), Some(Money::from_rupees(40_000)));
}

#[test]
fn the_brokers_figure_caps_an_entered_budget_when_it_is_known() {
    let settings = MarginSettings {
        entered_budget_paise: 100_000_000,
        authoritative_source: MarginSource::EnteredBudget,
        increase_with_realised_profit: false,
        decrease_with_realised_loss: false,
        refresh_seconds: 0,
        pad_percent: Some(100),
    };
    let unknown = effective(&settings, Ledger::default(), None);
    assert_eq!(unknown.authoritative(), Some(Money::from_rupees(1_000_000)));
    let broker_lower = effective(
        &settings,
        Ledger::default(),
        Some(Money::from_rupees(600_000)),
    );
    assert_eq!(
        broker_lower.authoritative(),
        Some(Money::from_rupees(600_000)),
        "the broker wins a disagreement"
    );
    let broker_higher = effective(
        &settings,
        Ledger::default(),
        Some(Money::from_rupees(5_000_000)),
    );
    assert_eq!(
        broker_higher.authoritative(),
        Some(Money::from_rupees(1_000_000))
    );
}
