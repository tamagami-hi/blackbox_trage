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
    let watcher = Watcher::new(
        config(ScanBand::Two, true, -1_000_000),
        generous_margin_settings(),
        running(),
        exposure,
        line.clone(),
    );
    let mut watcher = crate::box_arbitrage::watcher::support::quoting(watcher, &base);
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
                    (trading_midday() * 1_000 - 2, Money::from_rupees(50_000)),
                    (trading_midday() * 1_000 - 1, Money::from_rupees(-20_000)),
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
        )
        .on_wall(trading_midday);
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

fn budget_watcher(
    mode: crate::box_arbitrage::execution::records::Mode,
    realised_log: Vec<(i64, Money)>,
    margin: crate::control::profiles::MarginSettings,
) -> Watcher {
    let (_published, exposure) = watch::channel(Arc::new(
        crate::box_arbitrage::execution::orders::Exposure {
            mode,
            realised_log,
            ..crate::box_arbitrage::execution::orders::Exposure::default()
        },
    ));
    Watcher::new(
        config(ScanBand::Two, true, -1_000_000),
        margin,
        running(),
        exposure,
        crate::box_arbitrage::execution::line::detached(),
    )
    .on_wall(trading_midday)
}

fn following(
    source: crate::control::profiles::MarginSource,
    entered_rupees: i64,
) -> crate::control::profiles::MarginSettings {
    crate::control::profiles::MarginSettings {
        entered_budget_paise: entered_rupees * 100,
        authoritative_source: source,
        increase_with_realised_profit: true,
        decrease_with_realised_loss: true,
        refresh_seconds: 0,
        pad_percent: Some(100),
    }
}

fn broker_holds(
    rupees: i64,
) -> watch::Receiver<Arc<crate::box_arbitrage::margin::funds::FundState>> {
    let (sender, funds) =
        watch::channel(Arc::new(crate::box_arbitrage::margin::funds::FundState {
            funds: Some(crate::dhan::funds::Funds {
                available: Money::from_rupees(rupees),
                utilised: None,
                sod_limit: None,
                collateral: None,
                receivable: None,
                blocked_payout: None,
                withdrawable: None,
            }),
            held_at_reconciliation: Some(Money::ZERO),
            ..crate::box_arbitrage::margin::funds::FundState::default()
        }));
    drop(sender);
    funds
}

#[test]
fn the_budget_counts_only_today_and_only_since_the_baseline() {
    use crate::box_arbitrage::execution::records::Mode;
    use crate::control::profiles::MarginSource;

    let base = snapshot_with(5, 500, &box_ladder);
    let today_began = crate::market::clock::ist_day_began_ms(trading_midday() * 1_000);
    let mut watcher = budget_watcher(
        Mode::Paper,
        vec![
            (today_began - 1, Money::from_rupees(7_000)),
            (today_began + 100, Money::from_rupees(10_000)),
            (today_began + 300, Money::from_rupees(-4_000)),
        ],
        following(MarginSource::EnteredBudget, 100_000),
    )
    .accumulating(today_began + 200);

    let _ = watcher.evaluate_latest(&base, None, Instant::now(), RunState::Running);
    assert_eq!(
        watcher.budget().effective,
        Money::from_rupees(96_000),
        "yesterday's 7,000 never carries, and today's 10,000 came before the baseline"
    );

    let mut fresh = budget_watcher(
        Mode::Paper,
        vec![(today_began - 1, Money::from_rupees(7_000))],
        following(MarginSource::EnteredBudget, 100_000),
    )
    .accumulating(today_began - 86_400_000);
    let _ = fresh.evaluate_latest(&base, None, Instant::now(), RunState::Running);
    assert_eq!(
        fresh.budget().effective,
        Money::from_rupees(100_000),
        "a baseline set on an earlier day still starts today from the entered budget"
    );
}

#[test]
fn a_live_budget_never_grows_on_paper_profit() {
    use crate::box_arbitrage::execution::records::Mode;
    use crate::control::profiles::MarginSource;

    let base = snapshot_with(5, 500, &box_ladder);
    let mut watcher = budget_watcher(
        Mode::Live,
        vec![(trading_midday() * 1_000 - 1, Money::from_rupees(2_000))],
        following(MarginSource::EnteredBudget, 250_000),
    );

    let _ = watcher.evaluate_latest(&base, None, Instant::now(), RunState::Running);
    assert_eq!(
        watcher.budget().effective,
        Money::from_rupees(252_000),
        "the entered 2,50,000 plus the 2,000 the live book realised today"
    );
}

#[test]
fn the_account_margin_decides_in_paper_with_today_s_result_added() {
    use crate::box_arbitrage::execution::records::Mode;
    use crate::control::profiles::MarginSource;

    let base = snapshot_with(5, 500, &box_ladder);
    let today_began = crate::market::clock::ist_day_began_ms(trading_midday() * 1_000);
    let log = vec![
        (today_began - 1, Money::from_rupees(9_000)),
        (today_began + 1, Money::from_rupees(5_000)),
        (today_began + 2, Money::from_rupees(-2_000)),
    ];
    let mut watcher = budget_watcher(
        Mode::Paper,
        log.clone(),
        following(MarginSource::AccountMargin, 100_000),
    )
    .with_funds(broker_holds(300_000));
    let _ = watcher.evaluate_latest(&base, None, Instant::now(), RunState::Running);
    assert_eq!(
        watcher.budget().authoritative(),
        Some(Money::from_rupees(303_000)),
        "the broker's 3,00,000 plus today's paper 3,000; yesterday's never carries"
    );

    let mut edited_at_midday = budget_watcher(
        Mode::Paper,
        log.clone(),
        following(MarginSource::AccountMargin, 100_000),
    )
    .with_funds(broker_holds(300_000))
    .accumulating(today_began + 2);
    let _ = edited_at_midday.evaluate_latest(&base, None, Instant::now(), RunState::Running);
    assert_eq!(
        edited_at_midday.budget().authoritative(),
        Some(Money::from_rupees(303_000)),
        "the entered budget, which the account margin ignores, changed after the 5,000: the \
         whole day's paper result still counts"
    );

    let mut entered = budget_watcher(
        Mode::Paper,
        log,
        following(MarginSource::EnteredBudget, 100_000),
    )
    .with_funds(broker_holds(50_000));
    let _ = entered.evaluate_latest(&base, None, Instant::now(), RunState::Running);
    assert_eq!(
        entered.budget().authoritative(),
        Some(Money::from_rupees(103_000)),
        "in paper the broker's funds never cap the entered budget"
    );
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

#[test]
fn stock_options_are_kept_out_of_live_entries_unless_the_profile_lets_them_in() {
    use crate::box_arbitrage::execution::orders::Exposure;
    use crate::box_arbitrage::execution::records::Mode;

    let mut base = snapshot_with(5, 500, &box_ladder);
    for underlying in &mut base.underlyings {
        underlying.stock_option = true;
    }
    let selector = planned(&base, ScanBand::Two);
    let windows = selector.plan().expect("a plan").windows.len();
    let pass = |mode: Mode, allowed: bool| {
        let (_published, exposure) = watch::channel(Arc::new(Exposure {
            mode,
            ..Exposure::default()
        }));
        let mut settings = config(ScanBand::Two, true, -1_000_000);
        settings.stock_options_live = allowed;
        let mut watcher = Watcher::new(
            settings,
            generous_margin_settings(),
            running(),
            exposure,
            crate::box_arbitrage::execution::line::detached(),
        );
        funded(&mut watcher, &base, &selector);
        watcher.evaluate_latest(&base, selector.plan(), Instant::now(), RunState::Running)
    };

    let paper = pass(Mode::Paper, false);
    assert!(
        !paper.proposals.is_empty(),
        "paper goes on evaluating stock options"
    );
    assert_eq!(paper.duplication.stock_options_out_of_live, 0);

    let live = pass(Mode::Live, false);
    assert!(
        live.proposals.is_empty(),
        "no quote or margin call is spent on a stock option live will not take"
    );
    assert_eq!(live.duplication.stock_options_out_of_live, windows);

    let let_in = pass(Mode::Live, true);
    assert!(!let_in.proposals.is_empty());
    assert_eq!(let_in.duplication.stock_options_out_of_live, 0);
}
