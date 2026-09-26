use super::*;
use crate::box_arbitrage::watcher::support::trading_midday;

fn processed(
    published: &watch::Sender<Arc<crate::box_arbitrage::execution::orders::Exposure>>,
    positions: Vec<crate::box_arbitrage::execution::orders::HeldPosition>,
    ticket: u64,
) {
    published.send_replace(Arc::new(
        crate::box_arbitrage::execution::orders::Exposure {
            positions,
            processed: ticket,
            ..crate::box_arbitrage::execution::orders::Exposure::default()
        },
    ));
}

#[test]
fn a_queued_entry_is_not_proposed_again_and_its_margin_stays_held() {
    let base = snapshot_with(5, 500, &box_ladder);
    let selector = planned(&base, ScanBand::Two);
    let (published, exposure) = exposed(Vec::new(), &[]);
    let (line, _queue) = crate::box_arbitrage::execution::line::CommandLine::new(8);
    let mut watcher = Watcher::new(
        config(ScanBand::Two, true, -1_000_000),
        generous_margin_settings(),
        running(),
        exposure,
        line.clone(),
    );
    funded(&mut watcher, &base, &selector);
    let dispatch = crate::box_arbitrage::watcher::dispatch::Dispatch {
        commands: line,
        ..idle_dispatch()
    };

    let first = watcher.evaluate_latest(&base, selector.plan(), Instant::now(), RunState::Running);
    assert_eq!(first.proposals.len(), 1);
    let order = dispatch
        .entry(&base, &first.proposals[0])
        .expect("the proposal prices");
    let margin = order.margin.amount;
    assert!(dispatch.send(Command::Enter(Box::new(order))));

    let second = watcher.evaluate_latest(&base, selector.plan(), Instant::now(), RunState::Running);
    assert!(
        second.proposals.is_empty(),
        "a box whose entry is still queued must not be sent a second time"
    );
    assert_eq!(second.duplication.in_flight, 1);
    assert_eq!(watcher.stats().in_flight_entries, 1);
    assert_eq!(watcher.stats().in_flight_margin, Some(margin));

    processed(&published, Vec::new(), 1);
    let third = watcher.evaluate_latest(&base, selector.plan(), Instant::now(), RunState::Running);
    assert_eq!(
        third.proposals.len(),
        1,
        "processed and not on the book means it failed flat, so it is evaluated again"
    );
    assert_eq!(watcher.stats().in_flight_entries, 0);
    assert_eq!(watcher.stats().in_flight_margin, Some(Money::ZERO));
}

#[test]
fn an_exit_is_signalled_once_while_its_command_is_queued() {
    let base = snapshot_with(5, 500, &box_ladder);
    let selector = planned(&base, ScanBand::Two);
    let (published, exposure) = exposed(vec![held_at(&base, 0)], &[]);
    let (line, _queue) = crate::box_arbitrage::execution::line::CommandLine::new(8);
    let mut watcher = Watcher::new(
        config(ScanBand::Two, true, -1_000_000),
        generous_margin_settings(),
        running(),
        exposure,
        line.clone(),
    );
    let dispatch = crate::box_arbitrage::watcher::dispatch::Dispatch {
        commands: line,
        ..idle_dispatch()
    };

    let first = watcher.evaluate_latest(&base, selector.plan(), Instant::now(), RunState::Running);
    assert_eq!(
        first.exits.len(),
        1,
        "the held box meets its exit on this book"
    );
    assert!(dispatch.send(Command::Exit(Box::new(dispatch.exit(&first.exits[0])))));

    for _ in 0..3 {
        let queued =
            watcher.evaluate_latest(&base, selector.plan(), Instant::now(), RunState::Running);
        assert!(
            queued.exits.is_empty(),
            "every pass while the exit is queued used to send it again"
        );
        assert_eq!(watcher.stats().exits_held, 1);
        assert_eq!(watcher.stats().in_flight_exits, 1);
    }

    processed(&published, vec![held_at(&base, 0)], 1);
    let after = watcher.evaluate_latest(&base, selector.plan(), Instant::now(), RunState::Running);
    assert_eq!(
        after.exits.len(),
        1,
        "processed and still open means the exit did not take, so it is signalled afresh"
    );
    assert_eq!(watcher.stats().exits_held, 0);
}

#[test]
fn an_unwind_is_sent_once_while_its_command_is_queued() {
    use crate::box_arbitrage::execution::orders::{Exposure, ResidualBox};
    use crate::common::depth::Side;

    let base = snapshot_with(5, 500, &box_ladder);
    let selector = planned(&base, ScanBand::Two);
    let held = held_at(&base, 0);
    let residual = ResidualBox {
        intent: Arc::clone(&held.intent),
        security_ids: held.security_ids,
        opened_sides: [Side::Buy, Side::Sell, Side::Buy, Side::Sell],
        residual_units: [LOT, 0, 0, 0],
        requested: false,
    };
    let stranded = |ticket: u64| {
        Arc::new(Exposure {
            residual: vec![residual.clone()],
            processed: ticket,
            ..Exposure::default()
        })
    };
    let (published, exposure) = watch::channel(stranded(0));
    let (line, _queue) = crate::box_arbitrage::execution::line::CommandLine::new(8);
    let mut watcher = Watcher::new(
        config(ScanBand::Two, true, -1_000_000),
        generous_margin_settings(),
        running(),
        exposure,
        line.clone(),
    );
    let dispatch = crate::box_arbitrage::watcher::dispatch::Dispatch {
        commands: line,
        ..idle_dispatch()
    };

    let _ = watcher.evaluate_latest(&base, selector.plan(), Instant::now(), RunState::Running);
    let wanted = watcher.unwindable();
    assert_eq!(
        wanted.len(),
        1,
        "all or none: a stranded leg is unwound without anyone asking"
    );
    let (stuck, legs) = &wanted[0];
    let order = dispatch
        .unwind(&base, stuck, *legs)
        .expect("the residual prices");
    assert!(dispatch.send(Command::Unwind(Box::new(order))));

    let _ = watcher.evaluate_latest(&base, selector.plan(), Instant::now(), RunState::Running);
    assert!(
        watcher.unwindable().is_empty(),
        "the same unwind must not be queued again behind itself"
    );
    assert_eq!(watcher.stats().in_flight_unwinds, 1);

    published.send_replace(stranded(1));
    let _ = watcher.evaluate_latest(&base, selector.plan(), Instant::now(), RunState::Running);
    assert_eq!(
        watcher.unwindable().len(),
        1,
        "processed and still stranded means another attempt is due"
    );
}

#[test]
fn realised_profit_and_loss_move_the_budget_only_as_the_profile_allows() {
    use crate::control::profiles::{MarginSettings, MarginSource};

    let base = snapshot_with(5, 500, &box_ladder);
    let selector = planned(&base, ScanBand::Two);
    for (raise, lower, expected) in [
        (false, false, 100_000),
        (true, false, 150_000),
        (false, true, 80_000),
        (true, true, 130_000),
    ] {
        let (_published, exposure) = watch::channel(Arc::new(
            crate::box_arbitrage::execution::orders::Exposure {
                realised_log: vec![
                    (1, Money::from_rupees(50_000)),
                    (2, Money::from_rupees(-20_000)),
                ],
                ..crate::box_arbitrage::execution::orders::Exposure::default()
            },
        ));
        let mut watcher = Watcher::new(
            config(ScanBand::Two, true, -1_000_000),
            MarginSettings {
                entered_budget_paise: 10_000_000,
                authoritative_source: MarginSource::EnteredBudget,
                increase_with_realised_profit: raise,
                decrease_with_realised_loss: lower,
                refresh_seconds: 0,
                pad_percent: Some(100),
            },
            running(),
            exposure,
            crate::box_arbitrage::execution::line::detached(),
        );
        let _ = watcher.evaluate_latest(&base, selector.plan(), Instant::now(), RunState::Running);
        assert_eq!(
            watcher.budget().effective,
            Money::from_rupees(expected),
            "raise on profit {raise}, lower on loss {lower}"
        );
        assert_eq!(watcher.budget().base, Money::from_rupees(100_000));
    }
}

#[tokio::test]
async fn the_loop_times_an_entry_from_its_tick_to_the_moment_it_is_queued() {
    let mut base = snapshot_with(5, 500, &box_ladder);
    let selector = planned(&base, ScanBand::Two);
    let (line, mut queue) = crate::box_arbitrage::execution::line::CommandLine::new(8);
    let mut watcher = Watcher::new(
        config(ScanBand::Two, true, -1_000_000),
        generous_margin_settings(),
        running(),
        nothing_exposed(),
        line.clone(),
    )
    .on_wall(trading_midday);
    funded(&mut watcher, &base, &selector);
    let since = Instant::now()
        .checked_sub(std::time::Duration::from_millis(3))
        .expect("the clock is past three milliseconds");
    base.newest_update_us = Some(0);
    base.sequence = 6;
    let (snapshots, feed) = watch::channel(Arc::new(base));
    let dispatch = crate::box_arbitrage::watcher::dispatch::Dispatch {
        commands: line,
        ..idle_dispatch()
    };
    let (published, mut reports) = watch::channel(Vec::<u64>::new());

    let loop_task = tokio::spawn(run(
        feed,
        std::time::Duration::from_millis(20),
        watcher,
        selected(&selector),
        since,
        dispatch,
        move |outcome, _, _, _| {
            if !outcome.signalled_us.is_empty() {
                published.send_replace(outcome.signalled_us.clone());
            }
        },
    ));

    tokio::time::timeout(std::time::Duration::from_secs(2), reports.changed())
        .await
        .expect("a pass signals within two seconds")
        .expect("the loop publishes");
    let samples = reports.borrow_and_update().clone();
    assert_eq!(samples.len(), 1, "one entry was queued, so one sample");
    assert!(
        samples[0] >= 3_000,
        "the sample runs from the tick three milliseconds back: {} µs",
        samples[0]
    );
    let queued = queue.try_recv().expect("the entry is on the queue");
    let Command::Enter(order) = queued.command else {
        panic!("the queued command is the entry");
    };
    assert_eq!(
        order.tick_at,
        Some(since),
        "the order carries its tick so the executioner can time the establishment"
    );

    drop(snapshots);
    loop_task.await.expect("the loop ends when the feed does");
}

#[test]
fn the_budget_counts_earlier_days_and_only_what_was_realised_since_the_baseline() {
    use crate::box_arbitrage::margin::budget::Ledger;
    use crate::control::profiles::{MarginSettings, MarginSource};

    let base = snapshot_with(5, 500, &box_ladder);
    let (_published, exposure) = watch::channel(Arc::new(
        crate::box_arbitrage::execution::orders::Exposure {
            realised_log: vec![
                (100, Money::from_rupees(10_000)),
                (300, Money::from_rupees(-4_000)),
            ],
            ..crate::box_arbitrage::execution::orders::Exposure::default()
        },
    ));
    let mut watcher = Watcher::new(
        config(ScanBand::Two, true, -1_000_000),
        MarginSettings {
            entered_budget_paise: 10_000_000,
            authoritative_source: MarginSource::EnteredBudget,
            increase_with_realised_profit: true,
            decrease_with_realised_loss: true,
            refresh_seconds: 0,
            pad_percent: Some(100),
        },
        running(),
        exposure,
        crate::box_arbitrage::execution::line::detached(),
    )
    .accumulating(
        200,
        Some(crate::box_arbitrage::margin::budget::Ledgers {
            paper: Ledger {
                realised_gains: Money::from_rupees(7_000),
                realised_losses: Money::ZERO,
            },
            live: Ledger::default(),
        }),
    );

    let _ = watcher.evaluate_latest(&base, None, Instant::now(), RunState::Running);
    assert_eq!(
        watcher.budget().effective,
        Money::from_rupees(103_000),
        "7,000 from earlier days, less today's 4,000 loss; today's 10,000 came before the baseline"
    );
}

#[test]
fn a_live_budget_never_grows_on_paper_profit() {
    use crate::box_arbitrage::margin::budget::{Ledger, Ledgers};
    use crate::control::profiles::{MarginSettings, MarginSource};

    let base = snapshot_with(5, 500, &box_ladder);
    let (_published, exposure) = watch::channel(Arc::new(
        crate::box_arbitrage::execution::orders::Exposure {
            mode: crate::box_arbitrage::execution::records::Mode::Live,
            realised_log: vec![(300, Money::from_rupees(2_000))],
            ..crate::box_arbitrage::execution::orders::Exposure::default()
        },
    ));
    let mut watcher = Watcher::new(
        config(ScanBand::Two, true, -1_000_000),
        MarginSettings {
            entered_budget_paise: 25_000_000,
            authoritative_source: MarginSource::EnteredBudget,
            increase_with_realised_profit: true,
            decrease_with_realised_loss: true,
            refresh_seconds: 0,
            pad_percent: Some(100),
        },
        running(),
        exposure,
        crate::box_arbitrage::execution::line::detached(),
    )
    .accumulating(
        200,
        Some(Ledgers {
            paper: Ledger {
                realised_gains: Money::from_rupees(153_713),
                realised_losses: Money::ZERO,
            },
            live: Ledger::default(),
        }),
    );

    let _ = watcher.evaluate_latest(&base, None, Instant::now(), RunState::Running);
    assert_eq!(
        watcher.budget().effective,
        Money::from_rupees(252_000),
        "the entered 2,50,000 plus the 2,000 live boxes realised; paper's 1,53,713 counts only on paper"
    );
}

#[test]
fn an_unreadable_history_stops_entries_only_when_the_budget_follows_it() {
    use crate::control::profiles::MarginSettings;

    let base = snapshot_with(5, 500, &box_ladder);
    let selector = planned(&base, ScanBand::Two);
    for (follows, proposes) in [(true, false), (false, true)] {
        let mut watcher = Watcher::new(
            config(ScanBand::Two, true, -1_000_000),
            MarginSettings {
                increase_with_realised_profit: follows,
                ..generous_margin_settings()
            },
            running(),
            nothing_exposed(),
            crate::box_arbitrage::execution::line::detached(),
        )
        .accumulating(0, None);
        funded(&mut watcher, &base, &selector);

        let outcome =
            watcher.evaluate_latest(&base, selector.plan(), Instant::now(), RunState::Running);
        assert_eq!(
            !outcome.proposals.is_empty(),
            proposes,
            "follows realised profit: {follows}"
        );
        assert_eq!(outcome.admission.entries_stopped, follows);
        assert_eq!(watcher.budget().authoritative().is_some(), !follows);
    }
}

#[test]
fn a_second_box_on_an_underlying_that_holds_one_is_not_entered() {
    let base = snapshot_with(5, 500, &box_ladder);
    let selector = planned(&base, ScanBand::Two);
    let mut first = Watcher::new(
        config(ScanBand::Two, true, -1_000_000),
        generous_margin_settings(),
        running(),
        nothing_exposed(),
        crate::box_arbitrage::execution::line::detached(),
    );
    funded(&mut first, &base, &selector);
    let proposed = first.evaluate_latest(&base, selector.plan(), Instant::now(), RunState::Running);
    let symbol = proposed.proposals[0].symbol.to_string();
    let other_box = format!("{symbol}|{}|1|2|long", proposed.proposals[0].expiry);

    let (_published, exposure) = exposed(Vec::new(), &[other_box.as_str()]);
    let mut held = Watcher::new(
        config(ScanBand::Two, true, -1_000_000),
        generous_margin_settings(),
        running(),
        exposure,
        crate::box_arbitrage::execution::line::detached(),
    );
    funded(&mut held, &base, &selector);
    let second = held.evaluate_latest(&base, selector.plan(), Instant::now(), RunState::Running);

    assert!(
        second.proposals.is_empty(),
        "{symbol} already holds {other_box}, and max profit per underlying means one box"
    );
    assert_eq!(second.duplication.underlying_held, 1);
    assert_eq!(second.duplication.already_live, 0);
    assert_eq!(second.reserved_this_pass, Money::ZERO);
}
