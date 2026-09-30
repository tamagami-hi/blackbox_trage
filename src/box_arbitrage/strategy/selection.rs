use std::sync::Arc;
use std::time::{Duration, Instant};

use tokio::sync::watch;
use tokio::time::MissedTickBehavior;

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

pub(crate) async fn run<Ran>(
    mut snapshots: watch::Receiver<Arc<EvaluationSnapshot>>,
    spots: watch::Receiver<Arc<Spots>>,
    mut selector: Selector,
    every: Duration,
    published: watch::Sender<Arc<Selection>>,
    mut ran: Ran,
) where
    Ran: FnMut(SelectorSummary, u64),
{
    let mut ticks = tokio::time::interval(every);
    ticks.set_missed_tick_behavior(MissedTickBehavior::Skip);
    loop {
        ticks.tick().await;
        if snapshots.has_changed().is_err() {
            return;
        }
        let snapshot = snapshots.borrow_and_update().clone();
        let priced = Arc::clone(&spots.borrow());
        let started = Instant::now();
        selector.reconcile(&snapshot, &priced);
        let micros = elapsed_us(started);
        published.send_replace(Arc::new(Selection {
            plan: selector.shared_plan(),
        }));
        ran(selector.summary(), micros);
    }
}

#[cfg(test)]
#[path = "../../../tests/box_arbitrage/strategy/selection.rs"]
mod tests;
