use super::*;

fn next(
    keys: &[(BoxKey, Option<MarginKey>)],
    table: &MarginTable,
    now_ms: i64,
    refresh_ms: Option<i64>,
) -> Option<usize> {
    due(keys, table, now_ms, refresh_ms).first().copied()
}

use crate::common::money::Money;

fn key(width: i64) -> BoxKey {
    BoxKey {
        symbol: Arc::from("NIFTY"),
        expiry: Arc::from("2026-09-30"),
        lower_strike_units: 2_400_000_000,
        upper_strike_units: 2_400_000_000 + width * 5_000_000,
        direction: Direction::Long,
        product: ProductKind::Margin,
    }
}

fn asked() -> Option<MarginKey> {
    Some(MarginKey {
        contract_ids: [1, 2, 3, 4],
        direction: Direction::Long,
        quantity: 75,
        product: ProductKind::Margin,
        limit_units: [1, 1, 1, 1],
    })
}

fn measured(at_ms: i64) -> Entry {
    Entry::Measured {
        per_lot: Money::from_rupees(40_000),
        observed_at_ms: at_ms,
    }
}

#[test]
fn a_never_measured_key_goes_first_then_the_oldest_that_is_due() {
    let keys = vec![(key(1), asked()), (key(2), asked()), (key(3), asked())];
    let table = MarginTable::for_day(1)
        .recorded(key(1), measured(5_000))
        .recorded(key(3), measured(1_000));

    assert_eq!(
        next(&keys, &table, 100_000, Some(10_000)),
        Some(1),
        "the second box was never measured"
    );

    let full = table.recorded(key(2), measured(9_000));
    assert_eq!(
        next(&keys, &full, 100_000, Some(10_000)),
        Some(2),
        "every key is due, so the oldest measurement goes next"
    );
}

#[test]
fn a_refresh_of_zero_measures_each_key_once_per_session() {
    let keys = vec![(key(1), asked())];
    let table = MarginTable::for_day(1).recorded(key(1), measured(1));
    assert_eq!(next(&keys, &table, i64::MAX / 2, None), None);
}

#[test]
fn a_failed_key_waits_out_its_backoff_and_an_unpriceable_key_is_skipped() {
    let keys = vec![(key(1), asked()), (key(2), None)];
    let table = MarginTable::for_day(1).recorded(key(1), Entry::Failed { attempted_at_ms: 0 });

    assert_eq!(next(&keys, &table, FAILED_RETRY_MS - 1, None), None);
    assert_eq!(next(&keys, &table, FAILED_RETRY_MS, None), Some(0));
}

#[test]
fn a_throttled_measure_records_nothing_so_the_box_is_asked_again_at_once() {
    use crate::dhan::rate_limit::Refusal;

    assert_eq!(
        measured_entry(&Ok(Money::from_rupees(40_000)), 7_000),
        Some(measured(7_000)),
        "a measured box is recorded with the moment it was read"
    );
    assert_eq!(
        measured_entry(&Err(Refusal::Failed("timed out".to_owned())), 7_000),
        Some(Entry::Failed {
            attempted_at_ms: 7_000
        }),
        "a real failure blocks the box for its backoff"
    );
    assert_eq!(
        measured_entry(&Err(Refusal::Throttled("HTTP 429".to_owned())), 7_000),
        None,
        "a 429 is Dhan refusing the call, not a box that cannot be measured, so nothing is \
         written and the rotation asks again once the pause has passed"
    );
}

fn wide(widths: std::ops::Range<i64>) -> Vec<(BoxKey, Option<MarginKey>)> {
    widths.map(|width| (key(width), asked())).collect()
}

#[test]
fn a_batch_is_at_most_sixteen_the_never_measured_first_then_the_oldest_due() {
    let keys = wide(1..21);
    let table = MarginTable::for_day(1)
        .recorded(key(1), measured(3_000))
        .recorded(key(2), measured(1_000))
        .recorded(key(3), measured(2_000));

    let batch = due(&keys, &table, 100_000, Some(10_000));

    assert_eq!(batch.len(), BATCH);
    assert_eq!(batch[..3], [3, 4, 5], "the 17 never measured lead");
    assert!(
        batch.iter().all(|at| *at >= 3),
        "they fill the batch before any refresh"
    );

    let measured_all = (4..21).fold(table, |table, width| {
        table.recorded(key(width), measured(50_000 + width))
    });
    assert_eq!(
        due(&keys, &measured_all, 100_000, Some(10_000))[..3],
        [1, 2, 0],
        "then the oldest measurement first"
    );
}

#[test]
fn a_batch_fits_margin_senses_share_of_the_non_trading_second() {
    assert_eq!(
        BATCH as u64,
        crate::dhan::meters::NON_TRADING_BACKGROUND_PER_SECOND,
        "8 of Dhan's 20, the share that drew no 429; the rest stay with exact margins, fund reads \
         and login"
    );
}

#[test]
fn the_next_batch_starts_no_sooner_than_one_point_one_seconds_after_the_last_began() {
    assert_eq!(
        batch_wait(None),
        Duration::ZERO,
        "the first batch goes at once"
    );
    assert_eq!(
        batch_wait(Some(Duration::from_millis(300))),
        Duration::from_millis(800)
    );
    assert_eq!(batch_wait(Some(Duration::from_secs(2))), Duration::ZERO);
}

#[test]
fn the_cover_time_is_one_spacing_per_eight_boxes_a_recentre_adds() {
    assert_eq!(cover_time(0), Duration::ZERO);
    assert_eq!(cover_time(1), Duration::from_millis(1_100));
    assert_eq!(cover_time(8), Duration::from_millis(1_100));
    assert_eq!(cover_time(9), Duration::from_millis(2_200));
    assert_eq!(cover_time(1_270), Duration::from_millis(174_900));

    let before =
        MarginTable::for_day(1).banded(wide(1..11).into_iter().map(|(key, _)| key).collect());
    let after: std::collections::BTreeSet<BoxKey> =
        wide(5..21).into_iter().map(|(key, _)| key).collect();
    assert_eq!(
        before.added_by(&after),
        10,
        "only what the re-centre adds counts"
    );
}

#[test]
fn while_live_keeps_stock_options_out_margin_sense_measures_index_boxes_only() {
    use crate::box_arbitrage::margin::table::key_space;
    use crate::box_arbitrage::strategy::selector::ScanBand;
    use crate::box_arbitrage::watcher::support::{box_ladder, planned, snapshot_of};

    let mut snapshot = snapshot_of(4, 5, 500, &box_ladder);
    snapshot.underlyings[1].stock_option = true;
    snapshot.underlyings[3].stock_option = true;
    let selector = planned(&snapshot, ScanBand::Two);
    let plan = selector.plan().expect("a plan");
    let all = key_space(
        &snapshot,
        plan,
        &[Direction::Long, Direction::Short],
        ProductKind::Margin,
    );
    let stock = |key: &BoxKey| {
        snapshot
            .underlyings
            .iter()
            .any(|underlying| underlying.stock_option && underlying.symbol == key.symbol)
    };
    assert!(all.iter().any(|(key, _)| stock(key)));

    let everything = for_live(all.clone(), &snapshot, false);
    assert_eq!(
        everything.len(),
        all.len(),
        "paper, or live with stock options let in, measures every box"
    );

    let index = for_live(all.clone(), &snapshot, true);
    assert!(!index.is_empty());
    assert!(
        index.iter().all(|(key, _)| !stock(key)),
        "no margin call is spent on a box live will not take"
    );
    assert_eq!(
        index.len(),
        all.iter().filter(|(key, _)| !stock(key)).count()
    );
}
