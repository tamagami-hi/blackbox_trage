use std::sync::Arc;
use std::time::{Duration, Instant};

use tokio::sync::watch;

use super::selector::{ScanPlan, Selector, SelectorSummary};
use crate::market::clock::elapsed_us;
use crate::market_data::snapshot::EvaluationSnapshot;
use crate::market_data::spots::Spots;

#[derive(Clone, Debug, Default)]
pub(crate) struct Selection {
    pub(crate) plan: Option<Arc<ScanPlan>>,
}

impl Selection {
    pub(crate) fn plan_for(&self, snapshot: &EvaluationSnapshot) -> Option<&ScanPlan> {
        self.plan.as_deref().filter(|plan| {
            plan.generation == snapshot.generation
                && plan.universe_version == snapshot.universe_version
                && plan.underlyings == snapshot.underlyings.len()
        })
    }
}

pub(crate) struct Pace {
    pub(crate) every: Duration,
    pub(crate) cover: watch::Receiver<Duration>,
}

impl Pace {
    pub(crate) fn interval(&self) -> Duration {
        self.every.max(*self.cover.borrow())
    }
}

pub(crate) async fn run<Ran>(
    snapshots: watch::Receiver<Arc<EvaluationSnapshot>>,
    spots: watch::Receiver<Arc<Spots>>,
    selector: Selector,
    every: Duration,
    published: watch::Sender<Arc<Selection>>,
    ran: Ran,
) where
    Ran: FnMut(SelectorSummary, u64),
{
    let cover = watch::channel(Duration::ZERO).1;
    run_covered(
        snapshots,
        spots,
        selector,
        Pace { every, cover },
        published,
        ran,
    )
    .await;
}

pub(crate) async fn run_covered<Ran>(
    mut snapshots: watch::Receiver<Arc<EvaluationSnapshot>>,
    spots: watch::Receiver<Arc<Spots>>,
    mut selector: Selector,
    pace: Pace,
    published: watch::Sender<Arc<Selection>>,
    mut ran: Ran,
) where
    Ran: FnMut(SelectorSummary, u64),
{
    let mut last: Option<tokio::time::Instant> = None;
    loop {
        if let Some(began) = last {
            tokio::time::sleep(pace.every.saturating_sub(began.elapsed())).await;
            while began.elapsed() < pace.interval() {
                tokio::time::sleep(pace.interval().saturating_sub(began.elapsed())).await;
            }
        }
        if snapshots.has_changed().is_err() {
            return;
        }
        let snapshot = snapshots.borrow_and_update().clone();
        let priced = Arc::clone(&spots.borrow());
        let started = Instant::now();
        last = Some(tokio::time::Instant::now());
        selector.reconcile(&snapshot, &priced);
        let micros = elapsed_us(started);
        published.send_replace(Arc::new(Selection {
            plan: selector.shared_plan(),
        }));
        let cover = *pace.cover.borrow();
        ran(
            SelectorSummary {
                interval_ms: millis(pace.every.max(cover)),
                cover_ms: millis(cover),
                ..selector.summary()
            },
            micros,
        );
    }
}

fn millis(duration: Duration) -> u64 {
    u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
}

#[cfg(test)]
#[path = "../../../tests/box_arbitrage/strategy/selection.rs"]
mod tests;
