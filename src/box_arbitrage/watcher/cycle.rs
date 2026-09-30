use std::sync::Arc;
use std::time::{Duration, Instant};

use tokio::sync::watch;

use super::dispatch::Dispatch;
use super::evaluator::Evaluation;
use super::pending::Settling;
use super::scheduler::{Watcher, WatcherStats};
use crate::box_arbitrage::execution::orders::Command;
use crate::box_arbitrage::margin::budget::Budget;
use crate::box_arbitrage::strategy::selection::Selection;
use crate::common::money::Money;
use crate::market::clock::elapsed_us;
use crate::market_data::snapshot::EvaluationSnapshot;

pub(crate) fn latest(
    snapshots: &mut watch::Receiver<Arc<EvaluationSnapshot>>,
) -> Arc<EvaluationSnapshot> {
    snapshots.borrow_and_update().clone()
}

pub(crate) async fn run(
    mut snapshots: watch::Receiver<Arc<EvaluationSnapshot>>,
    heartbeat_ceiling: Duration,
    mut watcher: Watcher,
    selections: watch::Receiver<Arc<Selection>>,
    since: Instant,
    dispatch: Dispatch,
    mut publish: impl FnMut(&Evaluation, WatcherStats, Budget, Option<Money>),
) {
    let mut heartbeat = tokio::time::interval(heartbeat_ceiling);
    heartbeat.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

    loop {
        tokio::select! {
            changed = snapshots.changed() => {
                if changed.is_err() {
                    return;
                }
            }
            _ = heartbeat.tick() => {
                if snapshots.has_changed().is_err() {
                    return;
                }
                watcher.note_heartbeat();
            }
        }

        let snapshot = latest(&mut snapshots);
        let state = watcher.stance();
        if !state.admits_exits() {
            watcher.note_stopped(snapshot.sequence, state);
            publish(
                &Evaluation::default(),
                watcher.stats(),
                watcher.budget(),
                watcher.committed_margin(),
            );
            continue;
        }
        watcher.read_clock();
        let selection = Arc::clone(&selections.borrow());
        let mut outcome =
            watcher.evaluate_latest(&snapshot, selection.plan_for(&snapshot), since, state);
        let tick_at = snapshot
            .newest_update_us
            .map(|at| since + Duration::from_micros(at));
        for candidate in &outcome.proposals {
            if let Some(mut order) = dispatch.entry(&snapshot, candidate) {
                order.tick_at = tick_at;
                if dispatch.send(Command::Enter(Box::new(order)))
                    && let Some(tick_at) = tick_at
                {
                    outcome.signalled_us.push(elapsed_us(tick_at));
                }
            }
        }
        for signal in &outcome.exits {
            dispatch.send(Command::Exit(Box::new(dispatch.exit(signal))));
        }
        for settling in &outcome.settling {
            let command = match settling {
                Settling::Verify(intent) => Command::Verify(Arc::clone(intent)),
                Settling::Rewind(intent, reason) => Command::Rewind(Arc::clone(intent), *reason),
                Settling::Retry(order) => Command::Retry(order.clone()),
            };
            if !dispatch.send(command) {
                watcher.unsent(settling);
            }
        }
        for (residual, legs) in &watcher.unwindable() {
            if let Some(order) = dispatch.unwind(&snapshot, residual, *legs) {
                dispatch.send(Command::Unwind(Box::new(order)));
            }
        }
        let budget = watcher.budget();
        let committed = watcher.committed_margin();
        publish(&outcome, watcher.stats(), budget, committed);
    }
}
