use super::*;
use crate::box_arbitrage::strategy::fixtures::{
    flat_book, price_units, priced_legs, quantity, reference_budgets, reference_exit_policy,
    reference_position, terms, two_level_leg,
};
use crate::common::fees::DHAN_NSE_OPTIONS;
use crate::common::money::{Rate, format_rupees};

fn long_request(legs: &[LegQuote; BOX_LEGS]) -> BoxRequest<'_> {
    BoxRequest {
        legs,
        lower_strike_units: price_units(24_000),
        upper_strike_units: price_units(24_500),
        direction: Direction::Long,
        lot_multiplier: 1,
    }
}

#[test]
fn the_plan_fixture_nets_one_thousand_two_hundred_and_eighty_eight_rupees_fifty() {
    let budgets = reference_budgets();
    let net = expected_net(
        Money::from_paise(236_250),
        Money::from_rupees(176),
        Money::from_rupees(248),
        &budgets,
    )
    .expect("the fixture prices");

    assert_eq!(format_rupees(net), "1288.50");
    assert!(net >= budgets.entry_gate, "the plan's gate of 1200 passes");
}

#[test]
fn equality_at_the_expected_net_gate_passes() {
    let budgets = EntryBudgets {
        entry_gate: Money::from_rupees(1_200),
        ..reference_budgets()
    };
    let exactly_at_the_gate = expected_net(
        Money::from_rupees(2_250),
        Money::from_rupees(200),
        Money::from_rupees(200),
        &budgets,
    )
    .expect("prices");

    assert_eq!(exactly_at_the_gate, budgets.entry_gate);
    assert!(exactly_at_the_gate >= budgets.entry_gate);
}

#[test]
fn a_large_gross_edge_fails_when_charges_and_budgets_eat_the_net() {
    let budgets = reference_budgets();
    let gross_edge = Money::from_paise(236_250);

    let generous = expected_net(
        gross_edge,
        Money::from_rupees(176),
        Money::from_rupees(248),
        &budgets,
    )
    .expect("prices");
    let expensive = expected_net(
        gross_edge,
        Money::from_rupees(500),
        Money::from_rupees(600),
        &budgets,
    )
    .expect("prices");

    assert!(generous >= budgets.entry_gate);
    assert!(
        expensive < budgets.entry_gate,
        "the same unchanged positive gross edge must fail once charges rise"
    );
}

#[test]
fn the_entry_roles_reverse_with_the_direction() {
    assert_eq!(Role::LowerCall.entry_side(Direction::Long), Side::Buy);
    assert_eq!(Role::UpperCall.entry_side(Direction::Long), Side::Sell);
    assert_eq!(Role::UpperPut.entry_side(Direction::Long), Side::Buy);
    assert_eq!(Role::LowerPut.entry_side(Direction::Long), Side::Sell);

    for role in Role::ORDER {
        assert_eq!(
            role.entry_side(Direction::Short),
            role.entry_side(Direction::Long).reversed(),
            "a short box is the long box with every side reversed"
        );
    }
}

#[test]
fn a_long_box_pays_the_debit_and_a_short_box_receives_it() {
    let legs = priced_legs();
    let long = evaluate_entry(
        &long_request(&legs),
        &DHAN_NSE_OPTIONS,
        &reference_budgets(),
    )
    .expect("the long box prices");
    let short = evaluate_entry(
        &BoxRequest {
            direction: Direction::Short,
            ..long_request(&legs)
        },
        &DHAN_NSE_OPTIONS,
        &reference_budgets(),
    )
    .expect("the short box prices");

    assert!(long.debit > Money::ZERO, "a long box is entered at a debit");
    assert!(
        short.debit < Money::ZERO,
        "a short box is entered at a credit"
    );
    assert_eq!(long.quantity, quantity(100));
    assert_eq!(long.width_units, price_units(500));
}

#[test]
fn the_gross_edge_is_the_signed_width_payoff_less_the_debit() {
    let legs = priced_legs();
    let economics = evaluate_entry(
        &long_request(&legs),
        &DHAN_NSE_OPTIONS,
        &reference_budgets(),
    )
    .expect("the box prices");

    let payoff = signed_payoff(Direction::Long, price_units(500), quantity(100)).expect("prices");
    assert_eq!(payoff, Money::from_rupees(50_000));
    assert_eq!(
        economics.gross_edge,
        payoff.sub(economics.debit).expect("sums")
    );
}

#[test]
fn the_expected_net_never_reads_the_gross_edge_as_an_alternative_trigger() {
    let legs = priced_legs();
    let budgets = EntryBudgets {
        safety_buffer: Money::from_rupees(100_000),
        ..reference_budgets()
    };
    let economics =
        evaluate_entry(&long_request(&legs), &DHAN_NSE_OPTIONS, &budgets).expect("the box prices");

    assert!(economics.gross_edge > Money::ZERO);
    assert!(economics.expected_net < Money::ZERO);
    assert!(
        !economics.authorises_entry(budgets.entry_gate),
        "a positive gross edge must not authorise an entry on its own"
    );
}

#[test]
fn the_exit_charge_estimate_reverses_the_sides_rather_than_copying_the_entry_charges() {
    let legs = priced_legs();
    let economics = evaluate_entry(
        &long_request(&legs),
        &DHAN_NSE_OPTIONS,
        &reference_budgets(),
    )
    .expect("the box prices");

    assert_ne!(
        economics.entry_charges, economics.exit_charge_estimate,
        "reversing a side moves which premium attracts STT and stamp duty"
    );
    for leg in &economics.legs {
        assert_eq!(
            leg.entry_charges.brokerage,
            leg.exit_charge_estimate.brokerage
        );
        assert_ne!(
            leg.entry_charges.securities_transaction_tax,
            leg.exit_charge_estimate.securities_transaction_tax
        );
    }
}

#[test]
fn every_leg_carries_its_own_limit_from_its_own_worst_price() {
    let legs = priced_legs();
    let economics = evaluate_entry(
        &long_request(&legs),
        &DHAN_NSE_OPTIONS,
        &reference_budgets(),
    )
    .expect("the box prices");

    let lower_call = &economics.legs[0];
    assert_eq!(lower_call.side, Side::Buy);
    assert_eq!(lower_call.limit_price.units(), price_units(351));

    let upper_call = &economics.legs[1];
    assert_eq!(upper_call.side, Side::Sell);
    assert_eq!(upper_call.limit_price.units(), price_units(99));
}

#[test]
fn legs_that_disagree_on_lot_or_tick_are_refused_rather_than_taking_the_first() {
    let mut legs = priced_legs();
    legs[2].terms = ContractTerms {
        lot_size: 50,
        ..terms()
    };
    assert_eq!(
        evaluate_entry(
            &long_request(&legs),
            &DHAN_NSE_OPTIONS,
            &reference_budgets()
        ),
        Err(Unavailable::MismatchedTerms)
    );
}

#[test]
fn a_zero_lot_size_or_multiplier_cannot_price_a_box() {
    let mut legs = priced_legs();
    for leg in &mut legs {
        leg.terms = ContractTerms {
            lot_size: 0,
            ..terms()
        };
    }
    assert_eq!(
        evaluate_entry(
            &long_request(&legs),
            &DHAN_NSE_OPTIONS,
            &reference_budgets()
        ),
        Err(Unavailable::UnusableQuantity)
    );

    let priced = priced_legs();
    assert_eq!(
        evaluate_entry(
            &BoxRequest {
                lot_multiplier: 0,
                ..long_request(&priced)
            },
            &DHAN_NSE_OPTIONS,
            &reference_budgets()
        ),
        Err(Unavailable::UnusableQuantity)
    );
}

#[test]
fn strikes_that_do_not_ascend_are_refused() {
    let legs = priced_legs();
    assert_eq!(
        evaluate_entry(
            &BoxRequest {
                upper_strike_units: price_units(24_000),
                ..long_request(&legs)
            },
            &DHAN_NSE_OPTIONS,
            &reference_budgets()
        ),
        Err(Unavailable::StrikesNotAscending)
    );
}

#[test]
fn a_leg_without_enough_depth_names_the_role_that_failed() {
    let mut legs = priced_legs();
    legs[2] = two_level_leg([329, 328], [330, 331], [10, 10]);
    assert_eq!(
        evaluate_entry(
            &long_request(&legs),
            &DHAN_NSE_OPTIONS,
            &reference_budgets()
        ),
        Err(Unavailable::InsufficientDepth(Role::UpperPut))
    );
}

#[test]
fn the_three_reference_exit_rows_select_hold_then_capture_then_convergence() {
    let position = reference_position();
    let policy = reference_exit_policy();

    let rows = [
        (800_i64, None),
        (500, Some(ExitReason::ProfitCapture)),
        (200, Some(ExitReason::EdgeConverged)),
    ];

    for (remaining, expected) in rows {
        let closing = crate::box_arbitrage::strategy::report::closing_legs(2_000 - remaining)
            .expect("the closing fixture prices");
        let economics =
            evaluate_exit(&position, &closing, &policy, Forced::No).expect("the row prices");

        assert_eq!(
            economics.remaining_edge,
            Money::from_rupees(remaining),
            "the fixture must reproduce the plan's remaining edge"
        );
        assert_eq!(
            economics.captured_edge, economics.gross_pnl,
            "C equals P_gross"
        );
        assert_eq!(economics.reason, expected, "row R={remaining}");
    }
}

#[test]
fn the_reference_exit_rows_carry_the_plans_net_and_realisable_figures() {
    let position = reference_position();
    let policy = reference_exit_policy();

    for (remaining, net, realisable) in [
        (800_i64, "900.00", "650.00"),
        (500, "1200.00", "950.00"),
        (200, "1500.00", "1250.00"),
    ] {
        let closing = crate::box_arbitrage::strategy::report::closing_legs(2_000 - remaining)
            .expect("the closing fixture prices");
        let economics =
            evaluate_exit(&position, &closing, &policy, Forced::No).expect("the row prices");
        assert_eq!(format_rupees(economics.net_pnl), net);
        assert_eq!(format_rupees(economics.realisable_net), realisable);
    }
}

#[test]
fn the_convergence_threshold_takes_the_larger_of_the_floor_and_the_fraction() {
    let position = reference_position();
    let policy = reference_exit_policy();
    let closing = crate::box_arbitrage::strategy::report::closing_legs(1_800)
        .expect("the closing fixture prices");
    let economics = evaluate_exit(&position, &closing, &policy, Forced::No).expect("prices");

    assert_eq!(
        economics.convergence_threshold,
        Money::from_rupees(240),
        "twenty percent of a 1200 entry net beats the 200 floor"
    );
    assert_eq!(economics.profit_target, Money::from_rupees(900));

    let thin = OpenBox {
        expected_net_at_entry: Money::from_rupees(500),
        ..position
    };
    let floored = evaluate_exit(&thin, &closing, &policy, Forced::No).expect("prices");
    assert_eq!(
        floored.convergence_threshold,
        Money::from_rupees(200),
        "the floor binds once the fraction falls below it"
    );
}

#[test]
fn the_capture_alternatives_are_or_not_and() {
    let position = reference_position();
    let policy = ExitPolicy {
        minimum_capture_fraction: Rate::new(60, 100),
        ..reference_exit_policy()
    };
    let closing = crate::box_arbitrage::strategy::report::closing_legs(1_200)
        .expect("the closing fixture prices");
    let economics = evaluate_exit(&position, &closing, &policy, Forced::No).expect("prices");

    assert!(
        economics.floor_net < economics.profit_target,
        "the rupee arm fails at 650 against a 900 target"
    );
    assert_eq!(
        economics.reason,
        Some(ExitReason::ProfitCapture),
        "the ratio arm alone is enough, so the two alternatives are an OR"
    );
}

#[test]
fn a_passing_profit_floor_alone_is_not_an_exit() {
    let position = reference_position();
    let policy = reference_exit_policy();
    let closing = crate::box_arbitrage::strategy::report::closing_legs(1_200)
        .expect("the closing fixture prices");
    let economics = evaluate_exit(&position, &closing, &policy, Forced::No).expect("prices");

    assert!(economics.net_pnl.is_positive());
    assert!(economics.floor_net >= policy.minimum_exit_net);
    assert_eq!(
        economics.reason, None,
        "neither convergence nor capture fired, so a comfortable floor must hold"
    );
}

#[test]
fn convergence_into_a_negative_net_is_not_a_stop_loss() {
    let position = OpenBox {
        entry_charges_incurred: Money::from_rupees(3_000),
        ..reference_position()
    };
    let policy = reference_exit_policy();
    let closing = crate::box_arbitrage::strategy::report::closing_legs(1_800)
        .expect("the closing fixture prices");
    let economics = evaluate_exit(&position, &closing, &policy, Forced::No).expect("prices");

    assert!(economics.remaining_edge <= economics.convergence_threshold);
    assert!(!economics.net_pnl.is_positive());
    assert_eq!(
        economics.reason, None,
        "convergence with a negative net must not fire an exit"
    );
}

#[test]
fn a_drain_closes_at_a_loss_but_never_overrides_a_reason_that_already_fired() {
    let position = OpenBox {
        entry_charges_incurred: Money::from_rupees(3_000),
        ..reference_position()
    };
    let policy = reference_exit_policy();
    let closing = crate::box_arbitrage::strategy::report::closing_legs(1_800)
        .expect("the closing fixture prices");

    let quiet = evaluate_exit(&position, &closing, &policy, Forced::No).expect("prices");
    assert_eq!(quiet.reason, None);

    let drained = evaluate_exit(&position, &closing, &policy, Forced::Drain).expect("prices");
    assert_eq!(drained.reason, Some(ExitReason::Drain));
    assert!(
        !drained.net_pnl.is_positive(),
        "a drain closes at a loss; §7.3 decides when an exit is worth taking and a drain is \
         not asking"
    );

    let normal =
        evaluate_exit(&reference_position(), &closing, &policy, Forced::Drain).expect("prices");
    assert_eq!(
        normal.reason,
        Some(ExitReason::EdgeConverged),
        "a reason that fired on its merits is more informative than DRAIN, and the action is \
         the same"
    );
}

#[test]
fn the_capture_ratio_is_compared_by_cross_multiplication_and_is_not_clamped() {
    let three_quarters = Rate::new(75, 100);

    assert!(captured_fraction_at_least(
        Money::from_rupees(1_500),
        Money::from_rupees(2_000),
        three_quarters
    ));
    assert!(!captured_fraction_at_least(
        Money::from_units(149_999_999),
        Money::from_rupees(2_000),
        three_quarters
    ));
    assert!(
        captured_fraction_at_least(
            Money::from_rupees(3_000),
            Money::from_rupees(2_000),
            three_quarters
        ),
        "a ratio above one is not clamped"
    );
    assert!(
        captured_fraction_at_least(
            Money::from_rupees(1_500),
            Money::from_rupees(-2_000),
            three_quarters
        ),
        "the denominator is the magnitude of the entry edge, not its signed value"
    );
}

#[test]
fn a_zero_entry_gross_edge_leaves_the_capture_ratio_undefined_rather_than_infinite() {
    assert!(!captured_fraction_at_least(
        Money::from_rupees(1_000),
        Money::ZERO,
        Rate::new(75, 100)
    ));
}

#[test]
fn the_floor_basis_chooses_between_net_and_realisable_net() {
    let position = reference_position();
    let closing = crate::box_arbitrage::strategy::report::closing_legs(1_200)
        .expect("the closing fixture prices");

    let realisable =
        evaluate_exit(&position, &closing, &reference_exit_policy(), Forced::No).expect("prices");
    let net = evaluate_exit(
        &position,
        &closing,
        &ExitPolicy {
            floor_basis: FloorBasis::Net,
            ..reference_exit_policy()
        },
        Forced::No,
    )
    .expect("prices");

    assert_eq!(realisable.floor_net, realisable.realisable_net);
    assert_eq!(net.floor_net, net.net_pnl);
    assert_eq!(
        net.floor_net.sub(realisable.floor_net).expect("sums"),
        Money::from_rupees(250),
        "the two bases differ by exactly the exit allowance"
    );
}

#[test]
fn a_closing_walk_without_enough_depth_names_the_role() {
    let position = OpenBox {
        quantity: quantity(100),
        ..reference_position()
    };
    let mut legs = priced_legs();
    legs[1] = two_level_leg([100, 99], [101, 102], [10, 10]);

    assert_eq!(
        plan_exit(&position, &legs, &DHAN_NSE_OPTIONS),
        Err(Unavailable::InsufficientDepth(Role::UpperCall))
    );
}

#[test]
fn a_closing_walk_reverses_every_entry_side() {
    let position = OpenBox {
        quantity: quantity(100),
        ..reference_position()
    };
    let legs = [
        two_level_leg([349, 348], [350, 351], [60, 40]),
        two_level_leg([100, 99], [101, 102], [60, 40]),
        two_level_leg([329, 328], [330, 331], [60, 40]),
        two_level_leg([104, 103], [105, 106], [60, 40]),
    ];
    let closing = plan_exit(&position, &legs, &DHAN_NSE_OPTIONS).expect("the exit prices");

    for (index, role) in Role::ORDER.into_iter().enumerate() {
        assert_eq!(
            closing[index].side,
            role.entry_side(position.direction).reversed()
        );
    }
}

#[test]
fn a_flat_book_prices_both_directions_of_the_same_ladder() {
    let terms = terms();
    let legs = [
        LegQuote {
            depth: flat_book(349, 350, 100),
            terms,
        },
        LegQuote {
            depth: flat_book(100, 101, 100),
            terms,
        },
        LegQuote {
            depth: flat_book(329, 330, 100),
            terms,
        },
        LegQuote {
            depth: flat_book(104, 105, 100),
            terms,
        },
    ];

    for direction in [Direction::Long, Direction::Short] {
        let economics = evaluate_entry(
            &BoxRequest {
                direction,
                ..long_request(&legs)
            },
            &DHAN_NSE_OPTIONS,
            &reference_budgets(),
        )
        .expect("both directions price");
        assert_eq!(economics.direction, direction);
        assert_eq!(economics.legs.len(), BOX_LEGS);
    }
}

#[test]
fn the_fill_based_net_drops_the_entry_allowance_and_keeps_the_exit_one() {
    let budgets = reference_budgets();
    let detected = expected_net(
        Money::from_rupees(2_000),
        Money::from_rupees(150),
        Money::from_rupees(200),
        &budgets,
    )
    .expect("prices");
    let after_fill = expected_net_after_fill(
        Money::from_rupees(2_000),
        Money::from_rupees(150),
        Money::from_rupees(200),
        &budgets,
    )
    .expect("prices");

    assert_eq!(
        after_fill.sub(detected).expect("sums"),
        budgets.entry_slippage,
        "actual entry deterioration is already inside the filled debit, so the entry allowance \
         must not be deducted a second time"
    );
}

#[test]
fn an_established_box_carries_the_fill_based_net_and_the_entry_identity() {
    let legs = priced_legs();
    let budgets = reference_budgets();
    let economics =
        evaluate_entry(&long_request(&legs), &DHAN_NSE_OPTIONS, &budgets).expect("prices");
    let position = OpenBox::established(&economics, &budgets).expect("establishes");

    assert_eq!(position.filled_debit, economics.debit);
    assert_eq!(position.gross_edge_at_entry, economics.gross_edge);
    assert_eq!(position.entry_charges_incurred, economics.entry_charges);
    assert_eq!(
        position.expected_net_at_entry,
        economics
            .expected_net
            .add(budgets.entry_slippage)
            .expect("sums")
    );

    let payoff =
        signed_payoff(position.direction, position.width_units, position.quantity).expect("prices");
    assert_eq!(
        payoff.sub(position.gross_edge_at_entry).expect("sums"),
        position.filled_debit,
        "G_entry is the signed width payoff less the filled debit"
    );
}

#[test]
fn the_exit_thresholds_come_from_the_stored_entry_net_not_the_entry_gross() {
    let position = reference_position();
    let policy = reference_exit_policy();
    let closing = crate::box_arbitrage::strategy::report::closing_legs(1_800)
        .expect("the closing fixture prices");
    let economics = evaluate_exit(&position, &closing, &policy, Forced::No).expect("prices");

    assert_eq!(economics.convergence_threshold, Money::from_rupees(240));
    assert_eq!(economics.profit_target, Money::from_rupees(900));
    assert_ne!(
        economics.profit_target,
        Money::from_rupees(1_500),
        "seventy five percent of the 2000 entry gross would be 1500, which must never be the target"
    );
}

#[test]
fn a_walked_round_trip_on_one_book_loses_the_spread_rather_than_reporting_a_profit() {
    let legs = priced_legs();
    let budgets = reference_budgets();
    let economics =
        evaluate_entry(&long_request(&legs), &DHAN_NSE_OPTIONS, &budgets).expect("prices");
    let position = OpenBox::established(&economics, &budgets).expect("establishes");
    let closing = plan_exit(&position, &legs, &DHAN_NSE_OPTIONS).expect("the exit prices");
    let exit =
        evaluate_exit(&position, &closing, &reference_exit_policy(), Forced::No).expect("prices");

    assert!(
        !exit.gross_pnl.is_positive(),
        "buying the asks and selling the bids on the same book cannot make money"
    );
    assert_eq!(
        exit.reason, None,
        "a loss must not fire a normal exit reason"
    );
}

fn intrinsic_units(role: Role, settlement_units: i64, lower_units: i64, upper_units: i64) -> i64 {
    match role {
        Role::LowerCall => (settlement_units - lower_units).max(0),
        Role::UpperCall => (settlement_units - upper_units).max(0),
        Role::UpperPut => (upper_units - settlement_units).max(0),
        Role::LowerPut => (lower_units - settlement_units).max(0),
    }
}

#[test]
fn the_four_legs_settle_to_the_strike_width_at_every_settlement_price() {
    let lower_units = price_units(24_000);
    let upper_units = price_units(24_500);
    let size = quantity(100);
    let width_units = upper_units - lower_units;

    for settlement_units in [
        price_units(23_000),
        lower_units,
        price_units(24_250),
        upper_units,
        price_units(25_500),
    ] {
        for direction in [Direction::Long, Direction::Short] {
            let mut settled = Money::ZERO;
            for role in Role::ORDER {
                let leg = Money::from_units(
                    i128::from(intrinsic_units(
                        role,
                        settlement_units,
                        lower_units,
                        upper_units,
                    )) * i128::from(size.units()),
                );
                settled = match role.entry_side(direction) {
                    Side::Buy => settled.add(leg),
                    Side::Sell => settled.sub(leg),
                }
                .expect("the settlement legs sum");
            }

            assert_eq!(
                settled,
                signed_payoff(direction, width_units, size).expect("the payoff prices"),
                "the four roles must compose a box that settles to the signed width at \
                 settlement {settlement_units} going {}",
                direction.label()
            );
        }
    }
}

#[test]
fn a_transposed_put_role_would_break_the_settlement_identity() {
    let lower_units = price_units(24_000);
    let upper_units = price_units(24_500);
    let size = quantity(100);
    let settlement_units = price_units(24_250);

    let mut transposed = Money::ZERO;
    for role in Role::ORDER {
        let swapped = match role {
            Role::UpperPut => Role::LowerPut,
            Role::LowerPut => Role::UpperPut,
            other => other,
        };
        let leg = Money::from_units(
            i128::from(intrinsic_units(
                swapped,
                settlement_units,
                lower_units,
                upper_units,
            )) * i128::from(size.units()),
        );
        transposed = match role.entry_side(Direction::Long) {
            Side::Buy => transposed.add(leg),
            Side::Sell => transposed.sub(leg),
        }
        .expect("sums");
    }

    assert_ne!(
        transposed,
        signed_payoff(Direction::Long, upper_units - lower_units, size).expect("prices"),
        "the identity has to be sensitive to role order, or it proves nothing about the mapping"
    );
}

#[test]
fn a_realised_result_is_the_closing_cashflow_less_the_entry_cashflow_and_incurred_charges() {
    let entry_debit = Money::from_rupees(47_760);
    let exit_credit = Money::from_rupees(49_000);
    let charges_incurred = Money::from_rupees(354);

    let realised = realised_net(entry_debit, exit_credit, charges_incurred).expect("sums");

    assert_eq!(
        realised,
        exit_credit
            .sub(entry_debit)
            .and_then(|gross| gross.sub(charges_incurred))
            .expect("sums")
    );
    assert_eq!(format_rupees(realised), "886.00");
}

#[test]
fn a_realised_result_exceeds_the_realisable_estimate_by_exactly_the_exit_allowance() {
    let position = reference_position();
    let policy = reference_exit_policy();
    let closing = crate::box_arbitrage::strategy::report::closing_legs(1_800)
        .expect("the closing fixture prices");
    let estimate = evaluate_exit(&position, &closing, &policy, Forced::No).expect("prices");

    let incurred = position
        .entry_charges_incurred
        .add(estimate.exit_charge_estimate)
        .expect("sums");
    let realised =
        realised_net(position.filled_debit, estimate.closing_credit, incurred).expect("sums");

    assert_eq!(realised, estimate.net_pnl);
    assert_eq!(
        realised.sub(estimate.realisable_net).expect("sums"),
        policy.exit_slippage,
        "the exit allowance is a budget on the estimate only; a realised figure that carried it \
         would deduct a cost that never happened"
    );
}

#[test]
fn the_entry_safety_buffer_moves_the_exit_thresholds_and_nothing_else() {
    let generous = reference_position();
    let buffered = OpenBox {
        expected_net_at_entry: Money::from_rupees(1_050),
        ..generous
    };
    let policy = reference_exit_policy();
    let closing = crate::box_arbitrage::strategy::report::closing_legs(1_800)
        .expect("the closing fixture prices");

    let without = evaluate_exit(&generous, &closing, &policy, Forced::No).expect("prices");
    let with = evaluate_exit(&buffered, &closing, &policy, Forced::No).expect("prices");

    assert_eq!(without.gross_pnl, with.gross_pnl);
    assert_eq!(without.net_pnl, with.net_pnl);
    assert_eq!(without.realisable_net, with.realisable_net);
    assert_ne!(
        without.profit_target, with.profit_target,
        "the buffer reaches the exit only through the stored entry net, and only the thresholds"
    );
}

#[test]
fn a_charge_head_that_cannot_be_priced_makes_the_economics_unavailable_rather_than_free() {
    let legs = priced_legs();
    let unpriceable = RateCard {
        sell_securities_transaction_tax: Rate::new(i128::MAX, 1),
        ..DHAN_NSE_OPTIONS
    };

    assert_eq!(
        evaluate_entry(&long_request(&legs), &unpriceable, &reference_budgets()),
        Err(Unavailable::UnpricedCharges),
        "an unpriceable head must not be read as a free one"
    );
}

#[test]
fn an_unpriceable_closing_head_makes_the_exit_unavailable_rather_than_free() {
    let position = OpenBox {
        quantity: quantity(100),
        ..reference_position()
    };
    let legs = priced_legs();
    let unpriceable = RateCard {
        buy_stamp_duty: Rate::new(i128::MAX, 1),
        ..DHAN_NSE_OPTIONS
    };

    assert_eq!(
        plan_exit(&position, &legs, &unpriceable),
        Err(Unavailable::UnpricedCharges)
    );
}
