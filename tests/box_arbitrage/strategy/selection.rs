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

async fn passes_within(cover: Duration, every: Duration, window: Duration) -> usize {
    let snapshot = snapshot_with(5, 500, &box_ladder);
    let (_rest, spots) = watch::channel(Arc::new(centred_spots(&snapshot)));
    let (_feed, snapshots) = watch::channel(Arc::new(snapshot));
    let (published, _selections) = watch::channel(Arc::new(Selection::default()));
    let (_covering, covered) = watch::channel(cover);
    let passes = Arc::new(Mutex::new(0_usize));
    let counted = Arc::clone(&passes);
    let task = tokio::spawn(run_covered(
        snapshots,
        spots,
        Selector::new(Some(ScanBand::Two)),
        Pace {
            every,
            cover: covered,
        },
        published,
        move |_, _| *counted.lock().unwrap() += 1,
    ));
    tokio::time::sleep(window).await;
    task.abort();
    *passes.lock().unwrap()
}

#[tokio::test(start_paused = true)]
async fn the_selector_waits_for_margin_sense_to_cover_what_a_recentre_added() {
    assert_eq!(
        passes_within(
            Duration::from_millis(1_100),
            Duration::from_millis(100),
            Duration::from_millis(1_050)
        )
        .await,
        1,
        "a 1.1 s cover outlasts the 100 ms setting"
    );
    assert_eq!(
        passes_within(
            Duration::ZERO,
            Duration::from_millis(100),
            Duration::from_millis(1_050)
        )
        .await,
        11,
        "with nothing added the profile's interval holds"
    );
}

#[tokio::test(start_paused = true)]
async fn the_selector_waits_the_full_cover_even_past_its_sixty_second_setting_maximum() {
    let (cover, every) = (Duration::from_secs(88), Duration::from_secs(12));
    assert_eq!(
        passes_within(cover, every, Duration::from_millis(87_950)).await,
        1,
        "a first band of 1,270 boxes takes 88 s to cover, and the selector waits all of it"
    );
    assert_eq!(
        passes_within(cover, every, Duration::from_millis(88_050)).await,
        2
    );
}

#[tokio::test(start_paused = true)]
async fn each_pass_reports_the_interval_in_force_and_margin_senses_cover() {
    let snapshot = snapshot_with(5, 500, &box_ladder);
    let (_rest, spots) = watch::channel(Arc::new(centred_spots(&snapshot)));
    let (_feed, snapshots) = watch::channel(Arc::new(snapshot));
    let (published, _selections) = watch::channel(Arc::new(Selection::default()));
    let (_covering, covered) = watch::channel(Duration::from_millis(2_200));
    let reported = Arc::new(Mutex::new(Vec::<SelectorSummary>::new()));
    let kept = Arc::clone(&reported);
    let task = tokio::spawn(run_covered(
        snapshots,
        spots,
        Selector::new(Some(ScanBand::Two)),
        Pace {
            every: Duration::from_millis(1_000),
            cover: covered,
        },
        published,
        move |summary, _| kept.lock().unwrap().push(summary),
    ));
    tokio::time::sleep(Duration::from_millis(100)).await;
    task.abort();

    let first = *reported.lock().unwrap().first().expect("one pass ran");
    assert_eq!(
        (first.interval_ms, first.cover_ms),
        (2_200, 2_200),
        "the console shows what the selector actually waits, and why"
    );
}
