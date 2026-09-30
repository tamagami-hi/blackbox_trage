use std::sync::Mutex;

use super::*;
use crate::box_arbitrage::strategy::selector::ScanBand;
use crate::box_arbitrage::watcher::support::{box_ladder, centred_spots, planned, snapshot_with};

#[test]
fn a_plan_is_used_only_against_the_feed_generation_it_was_built_from() {
    let snapshot = snapshot_with(5, 500, &box_ladder);
    let selection = Selection {
        plan: planned(&snapshot, ScanBand::Two).shared_plan(),
    };
    assert!(selection.plan_for(&snapshot).is_some());

    let mut reconnected = snapshot.clone();
    reconnected.generation += 1;
    let mut rebuilt = snapshot.clone();
    rebuilt.universe_version += 1;

    assert!(
        selection.plan_for(&reconnected).is_none(),
        "strike slots index the old generation's contracts, so pricing them against the new \
         one would read the wrong books"
    );
    assert!(selection.plan_for(&rebuilt).is_none());
}

#[tokio::test(start_paused = true)]
async fn the_selector_publishes_on_its_own_timer_with_no_watcher_running() {
    let snapshot = snapshot_with(5, 500, &box_ladder);
    let (_rest, spots) = watch::channel(Arc::new(centred_spots(&snapshot)));
    let (_feed, snapshots) = watch::channel(Arc::new(snapshot));
    let (published, mut selections) = watch::channel(Arc::new(Selection::default()));
    let passes = Arc::new(Mutex::new(Vec::<SelectorSummary>::new()));
    let counted = Arc::clone(&passes);

    let task = tokio::spawn(run(
        snapshots,
        spots,
        Selector::new(Some(ScanBand::Two)),
        Duration::from_millis(100),
        published,
        move |summary, _| counted.lock().unwrap().push(summary),
    ));
    selections
        .changed()
        .await
        .expect("the first tick publishes");
    tokio::time::sleep(Duration::from_millis(250)).await;

    assert!(selections.borrow().plan.is_some());
    let passes = passes.lock().unwrap();
    assert_eq!(passes.len(), 3, "ticks at 0, 100 and 200 ms");
    assert_eq!(
        passes.last().map(|summary| summary.rebuilds),
        Some(1),
        "an unchanged book is reconciled on every tick and rebuilt only once"
    );
    task.abort();
}
