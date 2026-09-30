use super::*;

use std::sync::mpsc;
use std::time::Duration;

use futures_util::StreamExt;

use crate::box_arbitrage::execution::executioner::ExecutionReport;
use crate::box_arbitrage::execution::records::Mode;
use crate::box_arbitrage::margin::budget::{Budget, Ledger, effective};
use crate::box_arbitrage::margin::table::Coverage as MarginCoverage;
use crate::box_arbitrage::strategy::selector::SelectorSummary;
use crate::box_arbitrage::watcher::evaluator::Evaluation;
use crate::box_arbitrage::watcher::monitor::{BoxMark, Mark, MarkBook, Priced};
use crate::box_arbitrage::watcher::scheduler::WatcherStats;
use crate::box_arbitrage::watcher::summaries::Arm;
use crate::common::money::Money;
use crate::control::profiles::{MarginSettings, MarginSource};
use crate::market_data::Coverage;
use crate::market_data::state::DeepApplied;
use crate::server::state::depth_cells::DepthFrame;
use crate::server::state::views::EventKind;

fn budget() -> Budget {
    effective(
        &MarginSettings {
            entered_budget_paise: 10_000_000,
            authoritative_source: MarginSource::EnteredBudget,
            increase_with_realised_profit: false,
            decrease_with_realised_loss: false,
            refresh_seconds: 0,
            pad_percent: Some(100),
        },
        Ledger::default(),
        None,
    )
}

fn priced_mark() -> BoxMark {
    BoxMark {
        intent: Arc::from("2026-09-30-000001"),
        mode: Mode::Paper,
        opened_at_ms: 1_790_000_000_000,
        book_age_us: Some(1_000),
        book: MarkBook::Depth20,
        mark: Mark::Priced(Priced {
            net_pnl: Money::from_rupees(400),
            realisable_net: Money::from_rupees(350),
            floor_net: Money::from_rupees(350),
            remaining_edge: Money::from_rupees(200),
            closing_credit: Money::from_rupees(49_610),
            profit_target: Money::from_rupees(912),
            convergence_threshold: Money::from_rupees(321),
            minimum_exit_net: Money::from_rupees(101),
        }),
    }
}

fn the_trading_path_writes(engine: &EngineState) {
    engine.feed_frame(64, Coverage::default(), &[900], Some(420), 0);
    engine.feed_snapshot(7);
    engine.depth_frame(
        0,
        &DepthFrame {
            bytes: 128,
            packets: 2,
            gap_us: Some(900),
            decode_us: 12,
            at_ms: now_millis(),
        },
    );
    engine.depth_applied(
        &DeepApplied {
            routed: 2,
            fresh: 1,
            first_books: vec![250_000],
        },
        18,
        now_millis().div_euclid(1_000),
    );
    engine.selector_ran(SelectorSummary::default(), 30);
    engine.watcher_evaluated(
        Arm::DepthAware,
        WatcherStats {
            evaluation_us: Some(700),
            ..WatcherStats::default()
        },
        Evaluation {
            signalled_us: vec![810],
            ..Evaluation::default()
        },
        budget(),
        None,
    );
    engine.quote_call_measured(51_000, false);
    engine.execution_progress(ExecutionReport {
        backend: vec![40],
        ..ExecutionReport::default()
    });
    engine.note(EventKind::Execution, "a box was proposed");
}

#[test]
fn the_trading_path_never_waits_for_the_console() {
    let engine = EngineState::new();
    let console = engine.sender.subscribe();
    let held = console.borrow();
    let writer = engine.clone();
    let (finished, done) = mpsc::channel();
    let writing = std::thread::spawn(move || {
        the_trading_path_writes(&writer);
        let _ = finished.send(());
    });

    let in_time = done.recv_timeout(Duration::from_secs(2)).is_ok();
    drop(held);
    writing.join().expect("the writer thread finishes");
    assert!(
        in_time,
        "a frame, a capture, a depth frame and its apply, a selector pass, a watcher pass, a quote \
         timing, an executioner report and an event must all complete while a tab holds the \
         console's lock"
    );

    let snapshot = engine.snapshot();
    assert_eq!(snapshot.feed.frames, 1);
    assert_eq!(snapshot.evaluation.sequence, 7);
    assert_eq!(snapshot.feed.depth.frames, 1);
    let depth = snapshot.feed.depth.latency;
    assert_eq!(
        (
            depth.decode.worst,
            depth.apply.worst,
            depth.first_book.worst
        ),
        (Some(12), Some(18), Some(250_000)),
        "the depth path's own timings reach the console without the lock"
    );
    let latency = snapshot.metrics.expect("the metrics are derived").latency;
    assert_eq!(latency.universe_scan.last.value, Some(700));
    assert_eq!(latency.tick_to_signal.last.value, Some(810));
    assert_eq!(latency.backend.last.value, Some(40));
    assert!(
        snapshot
            .events
            .iter()
            .any(|event| event.text == "a box was proposed"),
        "an event noted off the critical section still reaches the console"
    );
}

const PAST_A_HEARTBEAT: Duration = Duration::from_millis(1_100);

#[tokio::test(start_paused = true)]
async fn a_second_tab_adds_no_build_and_receives_the_same_bytes() {
    let engine = EngineState::new();
    let mut first = std::pin::pin!(crate::server::http::tab_frames(engine.clone()));
    let mut second = std::pin::pin!(crate::server::http::tab_frames(engine.clone()));
    let (one, two) = tokio::join!(first.next(), second.next());
    let (one, two) = (one.expect("a frame"), two.expect("a frame"));
    assert!(
        Arc::ptr_eq(&one, &two),
        "both tabs must be handed the one serialisation, not a copy each"
    );

    let before = engine.hub().builds();
    tokio::time::sleep(PAST_A_HEARTBEAT).await;
    let (one, two) = tokio::join!(first.next(), second.next());
    let (one, two) = (one.expect("a frame"), two.expect("a frame"));
    assert!(Arc::ptr_eq(&one, &two));
    assert_eq!(
        engine.hub().builds() - before,
        1,
        "a quiet second is one heartbeat, built and serialised once for every tab"
    );
}

#[test]
fn every_surfaced_field_reaches_the_console() {
    let engine = EngineState::new();
    engine.feed_frame(
        64,
        Coverage {
            depth_unordered: 5,
            negative_quantity: 6,
            deep_packets: 7,
            ..Coverage::default()
        },
        &[],
        None,
        0,
    );
    let mut stats = WatcherStats {
        held_overnight: 2,
        expiring_open: 3,
        entries_after_entry_stop: 4,
        ..WatcherStats::default()
    };
    stats.margin = MarginCoverage {
        keys: 10,
        measured: 7,
        stale: 0,
        failed: 0,
        oldest_ms: Some(1_790_000_000_000),
    };
    engine.watcher_evaluated(
        Arm::DepthAware,
        stats,
        Evaluation {
            marks: vec![priced_mark()],
            ..Evaluation::default()
        },
        budget(),
        None,
    );

    let json = serde_json::to_value(engine.snapshot()).expect("the snapshot serialises");
    let watcher = &json["watcher"];
    assert_eq!(watcher["held_overnight"], 2);
    assert_eq!(watcher["expiring_open"], 3);
    assert_eq!(watcher["entries_after_entry_stop"], 4);
    assert_eq!(watcher["margin_unmeasured"], 3);
    assert_eq!(watcher["margin_oldest_ms"], 1_790_000_000_000_i64);
    let mark = &watcher["marks"]["rows"][0];
    assert_eq!(mark["closing_credit"], "49610.00");
    assert_eq!(mark["profit_target"], "912.00");
    assert_eq!(mark["convergence_threshold"], "321.00");
    assert_eq!(mark["minimum_exit_net"], "101.00");
    let market = &json["feed"]["market_data"];
    assert_eq!(market["depth_unordered"], 5);
    assert_eq!(market["negative_quantity"], 6);
    assert_eq!(market["deep_packets"], 7);
}
