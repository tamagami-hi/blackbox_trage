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
    watcher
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
