use super::*;

fn held_since(base: &crate::market_data::snapshot::EvaluationSnapshot, held_ms: i64) -> Watcher {
    let mut young = held_at(base, 0);
    young.opened_at_ms = trading_midday() * 1_000 - held_ms;
    let (_held, exposure) = exposed(vec![young], &[]);
    let mut holding = config(ScanBand::Two, true, -1_000_000);
    holding.minimum_hold_ms = 2_000;
    let mut watcher = Watcher::new(
        holding,
        generous_margin_settings(),
        running(),
        exposure,
        crate::box_arbitrage::execution::line::detached(),
    )
    .on_wall(trading_midday);
    funded(&mut watcher, base, &planned(base, ScanBand::Two));
    crate::box_arbitrage::watcher::support::quoting(watcher, base)
}

#[test]
fn a_box_younger_than_the_minimum_hold_keeps_its_exit_until_the_hold_passes() {
    let base = snapshot_with(5, 500, &box_ladder);
    let selector = planned(&base, ScanBand::Two);

    let mut young = held_since(&base, 1_999);
    let early = young.evaluate_latest(&base, selector.plan(), Instant::now(), RunState::Running);
    assert!(
        early.exits.is_empty(),
        "a box open under two seconds must not close on its merits yet"
    );
    assert_eq!(
        (
            young.stats().exits_waiting_hold,
            young.stats().exits_deferred_by_hold
        ),
        (1, 1)
    );

    let draining = young.evaluate_latest(
        &base,
        selector.plan(),
        Instant::now(),
        RunState::Draining(Drain::Halting),
    );
    assert!(
        !draining.exits.is_empty(),
        "a drain is a safety exit and never waits out the hold"
    );

    let mut held = held_since(&base, 2_000);
    let released = held.evaluate_latest(&base, selector.plan(), Instant::now(), RunState::Running);
    assert!(
        !released.exits.is_empty(),
        "at the hold the exit goes; the fixture closes on its merits"
    );
    assert_eq!(held.stats().exits_waiting_hold, 0);
}

#[test]
fn a_live_switch_on_a_touch_only_profile_proposes_nothing_and_says_why() {
    let base = snapshot_with(5, 500, &box_ladder);
    let selector = planned(&base, ScanBand::Two);
    let evaluate = |mode: crate::box_arbitrage::execution::records::Mode, quantity_aware: bool| {
        let (_held, exposure) = watch::channel(Arc::new(
            crate::box_arbitrage::execution::orders::Exposure {
                mode,
                ..crate::box_arbitrage::execution::orders::Exposure::default()
            },
        ));
        let mut watcher = Watcher::new(
            config(ScanBand::Two, quantity_aware, -1_000_000),
            generous_margin_settings(),
            running(),
            exposure,
            crate::box_arbitrage::execution::line::detached(),
        );
        funded(&mut watcher, &base, &selector);
        let outcome =
            watcher.evaluate_latest(&base, selector.plan(), Instant::now(), RunState::Running);
        (outcome.proposals.len(), watcher.stats().live_needs_depth)
    };

    let (paper, flagged) = evaluate(crate::box_arbitrage::execution::records::Mode::Paper, false);
    assert!(
        paper > 0 && !flagged,
        "paper may enter on the touch; the fixture must propose or this proves nothing"
    );
    assert_eq!(
        evaluate(crate::box_arbitrage::execution::records::Mode::Live, false),
        (0, true),
        "a live limit priced at the touch cannot size the order, so nothing is proposed"
    );
    let (live, flagged) = evaluate(crate::box_arbitrage::execution::records::Mode::Live, true);
    assert!(live > 0 && !flagged, "the depth-aware arm enters live");
}

#[test]
fn an_exit_asked_for_by_hand_skips_the_minimum_hold_and_names_itself_manual() {
    let base = snapshot_with(5, 500, &box_ladder);
    let selector = planned(&base, ScanBand::Two);

    let mut young = held_at(&base, 0);
    young.opened_at_ms = trading_midday() * 1_000 - 1;
    young.position.filled_debit = Money::from_rupees(500_000);
    let intent = Arc::clone(&young.intent);
    let exposure = crate::box_arbitrage::execution::orders::Exposure {
        positions: vec![young],
        exit_requested: std::iter::once(intent).collect(),
        ..crate::box_arbitrage::execution::orders::Exposure::default()
    };
    let mut holding = config(ScanBand::Two, true, -1_000_000);
    holding.minimum_hold_ms = 2_000;
    let mut watcher = Watcher::new(
        holding,
        generous_margin_settings(),
        running(),
        watch::channel(Arc::new(exposure)).1,
        crate::box_arbitrage::execution::line::detached(),
    )
    .on_wall(trading_midday);
    watcher = crate::box_arbitrage::watcher::support::quoting(watcher, &base);
    funded(&mut watcher, &base, &planned(&base, ScanBand::Two));

    let outcome =
        watcher.evaluate_latest(&base, selector.plan(), Instant::now(), RunState::Running);

    assert_eq!(
        outcome.exits.len(),
        1,
        "the operator's exit goes on the next pass, one millisecond into a two-second hold"
    );
    assert!(
        outcome.exits[0].net_pnl < Money::ZERO,
        "the box is under water, so no merit rule would have closed it: {:?}",
        outcome.exits[0].net_pnl
    );
    assert_eq!(
        outcome.exits[0].reason,
        crate::box_arbitrage::strategy::box_math::ExitReason::Manual
    );
    assert!(outcome.exits[0].forced, "a manual exit is a forced exit");
    assert_eq!(
        watcher.stats().exits_waiting_hold,
        0,
        "nothing was held back"
    );
    assert_eq!(watcher.stats().monitor.manual, 1);
}

#[test]
fn a_manual_request_outranks_a_drain_for_the_reason_the_journal_records() {
    let base = snapshot_with(5, 500, &box_ladder);
    let selector = planned(&base, ScanBand::Two);

    let mut held = held_at(&base, 0);
    held.opened_at_ms = trading_midday() * 1_000 - 60_000;
    held.position.filled_debit = Money::from_rupees(500_000);
    let intent = Arc::clone(&held.intent);
    let exposure = crate::box_arbitrage::execution::orders::Exposure {
        positions: vec![held],
        exit_requested: std::iter::once(intent).collect(),
        ..crate::box_arbitrage::execution::orders::Exposure::default()
    };
    let mut watcher = Watcher::new(
        config(ScanBand::Two, true, -1_000_000),
        generous_margin_settings(),
        running(),
        watch::channel(Arc::new(exposure)).1,
        crate::box_arbitrage::execution::line::detached(),
    )
    .on_wall(trading_midday);
    funded(&mut watcher, &base, &planned(&base, ScanBand::Two));

    let outcome = watcher.evaluate_latest(
        &base,
        selector.plan(),
        Instant::now(),
        RunState::Draining(Drain::Halting),
    );

    assert_eq!(
        outcome.exits[0].reason,
        crate::box_arbitrage::strategy::box_math::ExitReason::Manual,
        "a box the operator asked to close records MANUAL, not DRAIN"
    );
}

#[test]
fn with_a_pre_quote_an_open_box_rides_the_quote_poll_and_its_exit_waits_for_the_quote() {
    use crate::box_arbitrage::margin::poll::{Legs, QuotedLeg, QuotedLegs};
    let base = snapshot_with(5, 500, &box_ladder);
    let selector = planned(&base, ScanBand::Two);
    let now_ms = trading_midday() * 1_000;
    let mut young = held_at(&base, 0);
    young.opened_at_ms = now_ms - 2_500;
    let ids = young.security_ids;
    let (_held, exposure) = exposed(vec![young], &[]);
    let (riding, ridden) = watch::channel(Arc::new(Vec::<Legs>::new()));
    let riding = Arc::new(riding);
    let (quoting, quoted) = watch::channel(Arc::new(QuotedLegs::new()));
    let mut prequoted = config(ScanBand::Two, true, -1_000_000);
    prequoted.minimum_hold_ms = 2_000;
    prequoted.prequote_ms = Some(1_400);
    let mut watcher = Watcher::new(
        prequoted,
        generous_margin_settings(),
        running(),
        exposure,
        crate::box_arbitrage::execution::line::detached(),
    )
    .on_wall(trading_midday)
    .with_quotes(quoted, Arc::clone(&riding));
    funded(&mut watcher, &base, &selector);

    let waiting =
        watcher.evaluate_latest(&base, selector.plan(), Instant::now(), RunState::Running);
    assert!(
        waiting.exits.is_empty(),
        "no quote after 1,400 ms of the hold yet"
    );
    assert_eq!(watcher.stats().monitor.awaiting_prequote, 1);
    assert_eq!(ridden.borrow().as_slice(), &[ids], "its legs ride the poll");

    let legs = locate(&base, ids).expect("the legs are in the universe");
    quoting.send_replace(Arc::new(
        ids.iter()
            .zip(legs)
            .map(|(id, at)| {
                let depth = base.contracts[at].depth;
                (
                    *id,
                    QuotedLeg {
                        depth,
                        at_ms: now_ms - 500,
                    },
                )
            })
            .collect(),
    ));
    let decided =
        watcher.evaluate_latest(&base, selector.plan(), Instant::now(), RunState::Running);
    assert!(!decided.exits.is_empty(), "decided on Dhan's pre-quote");

    drop(watcher);
    assert!(
        ridden.borrow().is_empty(),
        "a stopped watcher carries nothing"
    );
}

#[test]
fn an_entering_box_rides_the_quote_poll_so_its_checks_read_dhans_quote() {
    use crate::box_arbitrage::margin::poll::{Legs, QuotedLegs};
    let base = snapshot_with(5, 500, &box_ladder);
    let selector = planned(&base, ScanBand::Two);
    let entering_ids = [91_001, 91_002, 91_003, 91_004];
    let exposure = crate::box_arbitrage::execution::orders::Exposure {
        unconfirmed: vec![crate::box_arbitrage::execution::share::UnconfirmedBox {
            intent: Arc::from("2026-09-23-000009"),
            security_ids: entering_ids,
            sides: [
                crate::common::depth::Side::Buy,
                crate::common::depth::Side::Sell,
                crate::common::depth::Side::Buy,
                crate::common::depth::Side::Sell,
            ],
            quantity_units: 100,
            filled_units: [100, 0, 0, 0],
            turnover: [Money::ZERO; crate::box_arbitrage::strategy::box_math::BOX_LEGS],
            reference_turnover: [Money::ZERO; crate::box_arbitrage::strategy::box_math::BOX_LEGS],
            expected_net: Money::from_rupees(1_000),
            entry_gate: Money::from_rupees(900),
            card: crate::common::fees::DHAN_NSE_OPTIONS,
            tick_units: 5_000,
            opened_at_ms: 0,
            rewinding: false,
            awaiting_retry: false,
            retries: 0,
            retry_paused_until_ms: None,
        }],
        ..crate::box_arbitrage::execution::orders::Exposure::default()
    };
    let (riding, ridden) = watch::channel(Arc::new(Vec::<Legs>::new()));
    let (_quoting, quoted) = watch::channel(Arc::new(QuotedLegs::new()));
    let mut watcher = Watcher::new(
        config(ScanBand::Two, true, -1_000_000),
        generous_margin_settings(),
        running(),
        watch::channel(Arc::new(exposure)).1,
        crate::box_arbitrage::execution::line::detached(),
    )
    .on_wall(trading_midday)
    .with_quotes(quoted, Arc::new(riding));
    funded(&mut watcher, &base, &selector);

    drop(watcher.evaluate_latest(&base, selector.plan(), Instant::now(), RunState::Running));

    assert_eq!(
        ridden.borrow().as_slice(),
        &[entering_ids],
        "a box still legging in is quoted with the open boxes, so its fail-safe and shares read \
         Dhan's quote"
    );
}
