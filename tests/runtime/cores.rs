use super::*;

#[test]
fn background_workers_run_ten_nicer_than_trading_workers() {
    let runtimes = build().expect("both runtimes start");

    let nice = observed(&runtimes);
    let wanted = wanted(&runtimes);

    assert_eq!(
        nice.trading,
        Some(wanted.trading),
        "the feed, the watcher and the executioner keep the share the process started with"
    );
    assert_eq!(
        nice.background,
        Some(wanted.background),
        "HTTP, the collector and Margin Sense yield to trading work under load; lowering a \
         thread's priority needs no capability, so this must hold on any host"
    );
    assert_eq!(
        nice.background
            .zip(nice.trading)
            .map(|(low, high)| low - high),
        Some(BACKGROUND_NICER_BY),
        "what matters is the gap, whatever nice the process itself was started at"
    );
}

#[test]
fn the_gap_is_kept_when_the_process_itself_was_started_nicer() {
    assert_eq!(
        wanted_from(0),
        Wanted {
            trading: 0,
            background: 10
        }
    );
    assert_eq!(
        wanted_from(5),
        Wanted {
            trading: 5,
            background: 15
        },
        "a process started at nice 5 cannot raise trading to 0 without a capability, so the gap \
         moves with it rather than the trading threads being left level with background"
    );
}

#[test]
fn each_runtime_names_its_threads_so_top_h_tells_them_apart() {
    let runtimes = build().expect("both runtimes start");

    let trading = runtimes.trading.block_on(
        runtimes
            .trading
            .spawn(async { std::thread::current().name().map(str::to_owned) }),
    );
    let background = runtimes.background.block_on(
        runtimes
            .background
            .spawn(async { std::thread::current().name().map(str::to_owned) }),
    );

    assert!(
        trading
            .expect("the trading task finishes")
            .is_some_and(|name| name.starts_with("trading-")),
        "a task on the trading runtime must land on a trading thread"
    );
    assert!(
        background
            .expect("the background task finishes")
            .is_some_and(|name| name.starts_with("background-")),
        "and a background task on a background thread"
    );
}

#[test]
fn a_handle_to_one_runtime_places_work_there_from_inside_the_other() {
    let runtimes = build().expect("both runtimes start");
    let trading = runtimes.trading.handle().clone();

    let landed = runtimes.background.block_on(async move {
        let here = tokio::spawn(async { std::thread::current().name().map(str::to_owned) })
            .await
            .expect("the background task finishes");
        let there = trading
            .spawn(async { std::thread::current().name().map(str::to_owned) })
            .await
            .expect("the spawned task finishes");
        (here, there)
    });

    assert!(
        landed.0.is_some_and(|name| name.starts_with("background-")),
        "a plain spawn inside block_on stays on the background runtime"
    );
    assert!(
        landed.1.is_some_and(|name| name.starts_with("trading-")),
        "a handle passed down must place the engine's work on the trading runtime, which is how \
         the feed, the watcher and the executioner keep the normal priority"
    );
}

#[test]
fn block_on_itself_runs_on_the_calling_thread_not_a_worker() {
    let runtimes = build().expect("both runtimes start");
    std::thread::Builder::new()
        .name("driver".to_owned())
        .spawn(move || {
            let on = runtimes
                .background
                .block_on(async { std::thread::current().name().map(str::to_owned) });
            assert_eq!(
                on.as_deref(),
                Some("driver"),
                "block_on drives the future on the caller, so main is not one of the workers the \
                 nice values govern"
            );
        })
        .expect("the driver thread starts")
        .join()
        .expect("the driver thread finishes");
}

#[test]
fn the_startup_line_reads_the_nice_values_back_rather_than_assuming_them() {
    let asked = wanted_from(0);
    let both = announcement(
        22,
        asked,
        Niceness {
            trading: Some(0),
            background: Some(10),
        },
    );
    assert_eq!(
        both,
        "Two runtimes of 2 workers on 22 cores, unpinned: trading at nice 0, background at \
         nice 10"
    );
    let refused = announcement(
        2,
        asked,
        Niceness {
            trading: Some(0),
            background: Some(0),
        },
    );
    assert!(
        refused.contains("background at nice 0, not the 10 asked for"),
        "a nice value that did not take must be said plainly, not assumed: {refused}"
    );
    let unreadable = announcement(
        2,
        asked,
        Niceness {
            trading: None,
            background: Some(10),
        },
    );
    assert!(
        unreadable.contains("trading at an unreadable nice value"),
        "and an unreadable one must not read as the value asked for: {unreadable}"
    );
}
