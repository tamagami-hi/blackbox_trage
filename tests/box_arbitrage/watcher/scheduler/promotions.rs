use super::*;
use crate::box_arbitrage::margin::poll::{Legs, QuotedLeg, QuotedLegs};

#[test]
fn disabling_depth_keeps_the_qualifying_rule_and_carries_open_boxes_on_the_quote_poll() {
    let base = snapshot_with(5, 500, &box_ladder);
    let selector = planned(&base, ScanBand::Two);
    let held = held_at(&base, 0);
    let ids = held.security_ids;
    let (_held, exposure) = exposed(vec![held], &[]);
    let (riding, ridden) = watch::channel(Arc::new(Vec::<Legs>::new()));
    let (_quoting, quoted) = watch::channel(Arc::new(QuotedLegs::new()));
    let mut settings = config(ScanBand::Two, true, -1_000_000);
    settings.depth_feed = false;
    settings.quote_before_depth = true;
    let mut watcher = Watcher::new(
        settings,
        generous_margin_settings(),
        running(),
        exposure,
        crate::box_arbitrage::execution::line::detached(),
    )
    .on_wall(trading_midday)
    .with_quotes(quoted, Arc::new(riding));
    funded(&mut watcher, &base, &selector);

    let outcome =
        watcher.evaluate_latest(&base, selector.plan(), Instant::now(), RunState::Running);

    assert_eq!(ridden.borrow().as_slice(), &[ids]);
    assert_eq!(
        watcher.stats().promotions,
        crate::box_arbitrage::watcher::promotion::PromotionCounts::default()
    );
    assert!(outcome.watch.is_empty(), "the depth feed has no watchlist");
    assert_eq!(
        outcome.marks[0].book,
        crate::box_arbitrage::watcher::monitor::MarkBook::Quote
    );
}

#[test]
fn with_the_quote_before_20_level_on_a_box_reaches_the_watchlist_only_after_dhans_quote() {
    let base = snapshot_with(5, 500, &box_ladder);
    let selector = planned(&base, ScanBand::Two);
    let now_ms = trading_midday() * 1_000;
    let (_held, exposure) = exposed(Vec::new(), &[]);
    let (riding, ridden) = watch::channel(Arc::new(Vec::<Legs>::new()));
    let (quoting, quoted) = watch::channel(Arc::new(QuotedLegs::new()));
    let mut filtering = config(ScanBand::Two, true, -1_000_000);
    filtering.quote_before_depth = true;
    let mut watcher = Watcher::new(
        filtering,
        generous_margin_settings(),
        running(),
        exposure,
        crate::box_arbitrage::execution::line::detached(),
    )
    .on_wall(trading_midday)
    .with_depth_sockets(
        watch::channel(crate::dhan::depth_slots::Capacity {
            ceiling: 2,
            open: 2,
        })
        .1,
    )
    .with_quotes(quoted, Arc::new(riding));
    funded(&mut watcher, &base, &selector);

    let first = watcher.evaluate_latest(&base, selector.plan(), Instant::now(), RunState::Running);
    assert!(
        first.watch.is_empty(),
        "nothing goes on the 20-level socket unquoted"
    );
    let asked = ridden.borrow().to_vec();
    assert!(!asked.is_empty(), "the listed boxes ride the quote poll");
    assert_eq!(watcher.stats().promotions.waiting, asked.len());

    let by_id: std::collections::BTreeMap<i32, usize> = base
        .contracts
        .iter()
        .enumerate()
        .map(|(at, contract)| (contract.security_id, at))
        .collect();
    quoting.send_replace(Arc::new(
        asked
            .iter()
            .flatten()
            .map(|id| {
                let depth = base.contracts[by_id[id]].depth;
                (
                    *id,
                    QuotedLeg {
                        depth,
                        at_ms: now_ms,
                    },
                )
            })
            .collect(),
    ));
    let second = watcher.evaluate_latest(&base, selector.plan(), Instant::now(), RunState::Running);

    assert_eq!(second.watch.len(), asked.len(), "each clears at the quote");
    assert_eq!(watcher.stats().promotions.promoted, asked.len());
    assert!(ridden.borrow().is_empty(), "promoted boxes stop riding");
}
