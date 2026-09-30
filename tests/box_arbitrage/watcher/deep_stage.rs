use crate::box_arbitrage::strategy::selector::ScanBand;
use crate::box_arbitrage::watcher::config::{NearWatch, WatcherConfig};
use crate::box_arbitrage::watcher::deep_stage::StageTwo;
use crate::box_arbitrage::watcher::evaluator::{
    Evaluation, Qualifying, Scratch, WatchRank, evaluate,
};
use crate::box_arbitrage::watcher::support::{
    Ladder, box_ladder, config, nothing_live, planned, primed_admission, snapshot_with,
};
use crate::common::money::Money;
use crate::dhan::depth_packets::DEEP_LEVELS;
use crate::dhan::feed_packets::DepthSide;
use crate::market_data::deep::DeepQuote;
use crate::market_data::snapshot::EvaluationSnapshot;

fn with_twenty_levels(snapshot: &mut EvaluationSnapshot, ask_shift_units: i64) {
    snapshot.deep = snapshot
        .contracts
        .iter()
        .enumerate()
        .map(|(at, contract)| {
            let touch = contract.depth[0];
            let tick = contract.terms.tick_size_units;
            let ladder = |from: Option<i64>, step: i64| -> [DepthSide; DEEP_LEVELS] {
                std::array::from_fn(|level| DepthSide {
                    price_units: from.map(|price| price + step * level as i64),
                    quantity: 500,
                    orders: 1,
                })
            };
            DeepQuote {
                at,
                security_id: contract.security_id,
                bids: ladder(touch.bid.price_units, -tick),
                asks: ladder(touch.ask.price_units.map(|ask| ask + ask_shift_units), tick),
                live: true,
                revision: 1,
                age_us: Some(0),
            }
        })
        .collect();
}

fn pass(snapshot: &EvaluationSnapshot, settings: &WatcherConfig) -> Evaluation {
    let selector = planned(snapshot, ScanBand::Two);
    let plan = selector.plan().expect("a plan");
    let mut scratch = Scratch::default();
    let mut admission = primed_admission(snapshot, plan, settings);
    evaluate(
        snapshot,
        plan,
        settings,
        &mut scratch,
        &mut admission.state(),
        &nothing_live(),
    )
}

fn confirming() -> WatcherConfig {
    WatcherConfig {
        stage_two: StageTwo::Confirms,
        ..config(ScanBand::Two, true, -1_000_000)
    }
}

#[test]
fn a_qualifying_box_with_no_twenty_level_book_waits_and_is_asked_for() {
    let snapshot = snapshot_with(5, 500, &box_ladder);

    let outcome = pass(&snapshot, &confirming());

    assert!(
        outcome.proposals.is_empty(),
        "no box goes to Dhan's quote without stage 2"
    );
    assert!(outcome.deep.waiting > 0);
    assert!(
        outcome
            .detected
            .iter()
            .all(|found| found.status == Qualifying::AwaitingDepth)
    );
    assert!(
        outcome
            .watch
            .iter()
            .any(|watched| watched.rank == WatchRank::Qualifying),
        "a box waiting on depth is what the depth feed must subscribe"
    );
}

#[test]
fn a_box_whose_twenty_level_book_agrees_is_proposed() {
    let mut snapshot = snapshot_with(5, 500, &box_ladder);
    with_twenty_levels(&mut snapshot, 0);

    let outcome = pass(&snapshot, &confirming());

    assert!(!outcome.proposals.is_empty());
    assert!(outcome.deep.passed > 0);
    assert_eq!(outcome.deep.waiting, 0);
}

#[test]
fn a_box_the_twenty_level_book_prices_short_of_the_gate_is_held_back() {
    let mut snapshot = snapshot_with(5, 500, &box_ladder);
    let gate = pass(&snapshot, &config(ScanBand::Two, true, -1_000_000))
        .depth
        .best_net_units
        .expect("the 5-level book prices boxes");
    let mut settings = confirming();
    settings.budgets.entry_gate = Money::from_units(gate);
    with_twenty_levels(&mut snapshot, 50 * 100_000);

    let outcome = pass(&snapshot, &settings);

    assert!(
        outcome.proposals.is_empty(),
        "every ask ₹50 dearer on the depth feed: the dead-strike pattern, caught before the quote"
    );
    assert!(outcome.deep.short > 0);
    assert!(
        outcome
            .detected
            .iter()
            .any(|found| found.status == Qualifying::ShortAtDepth)
    );
}

#[test]
fn with_confirmation_off_the_twenty_level_book_does_not_gate() {
    let snapshot = snapshot_with(5, 500, &box_ladder);

    let outcome = pass(&snapshot, &config(ScanBand::Two, true, -1_000_000));

    assert!(!outcome.proposals.is_empty());
    assert_eq!(
        outcome.deep.waiting + outcome.deep.passed + outcome.deep.short,
        0
    );
}

fn edge_ladder(at: usize) -> Ladder {
    let step = i64::try_from(at).expect("small") * 45;
    Ladder {
        call_bid: 500 - step,
        call_ask: 501 - step,
        put_bid: 100 + step,
        put_ask: 101 + step,
    }
}

#[test]
fn a_box_near_the_gate_is_listed_and_watched_and_one_below_the_share_is_not() {
    let snapshot = snapshot_with(5, 500, &edge_ladder);
    let best = pass(&snapshot, &config(ScanBand::Two, true, -1_000_000))
        .depth
        .best_net_units
        .expect("the 5-level book prices boxes");
    let mut settings = config(ScanBand::Two, true, -1_000_000);
    settings.budgets.entry_gate = Money::from_units(best * 10 / 9 + 1);
    settings.near = Some(NearWatch {
        percent: 80,
        linger_ms: 5_000,
    });

    let outcome = pass(&snapshot, &settings);

    assert!(
        best > 0,
        "the fixture must price a profitable box, not {best}"
    );
    assert!(
        outcome.proposals.is_empty(),
        "the best box is about 90% of the gate"
    );
    assert!(
        outcome
            .detected
            .iter()
            .any(|found| found.status == Qualifying::Near)
    );
    assert!(outcome.watch.iter().all(
        |watched| matches!(watched.rank, WatchRank::Near { nearness_bp } if nearness_bp >= 8_000)
    ));
    assert!(!outcome.watch.is_empty());

    settings.near = Some(NearWatch {
        percent: 95,
        linger_ms: 5_000,
    });
    let stricter = pass(&snapshot, &settings);
    assert!(stricter.watch.is_empty(), "nothing reaches 95% of the gate");
    assert!(stricter.detected.is_empty());
}

fn deciding() -> WatcherConfig {
    WatcherConfig {
        stage_two: StageTwo::Decides,
        ..config(ScanBand::Two, true, -1_000_000)
    }
}

fn five_level_best(snapshot: &EvaluationSnapshot) -> i128 {
    pass(snapshot, &config(ScanBand::Two, true, -1_000_000))
        .depth
        .best_net_units
        .expect("the 5-level book prices boxes")
}

#[test]
fn a_box_only_the_twenty_level_book_clears_is_proposed_when_it_decides_and_not_when_it_confirms() {
    let mut snapshot = snapshot_with(5, 500, &box_ladder);
    let five = five_level_best(&snapshot);
    with_twenty_levels(&mut snapshot, -50_000);
    let gate = Money::from_units(five + 1);

    let mut confirms = confirming();
    confirms.budgets.entry_gate = gate;
    assert!(
        pass(&snapshot, &confirms).proposals.is_empty(),
        "confirming, the 5-level book must pass first"
    );
    confirms.budgets.entry_gate = Money::from_units(five);
    let confirmed = pass(&snapshot, &confirms);
    assert!(
        confirmed
            .proposals
            .iter()
            .all(|proposal| !proposal.twenty_decided),
        "a box the 5-level feed decided is never sent without the quote"
    );

    let mut decides = deciding();
    decides.budgets.entry_gate = gate;
    let outcome = pass(&snapshot, &decides);
    let proposal = outcome
        .proposals
        .first()
        .expect("the 20-level book alone decides it");
    assert!(
        proposal.economics.expected_net.units() > five,
        "the proposal carries the 20-level walk's economics, not the 5-level's"
    );
    assert!(
        proposal.twenty_decided,
        "marked, so a quote-off profile sends it on the 20-level walk"
    );
    assert!(outcome.deep.passed > 0);
    assert!(
        outcome
            .detected
            .iter()
            .any(|found| found.status == Qualifying::Proposed),
        "the underlying reads as proposed, not near"
    );
}

#[test]
fn a_box_short_on_the_twenty_level_book_is_held_back_when_it_decides() {
    let mut snapshot = snapshot_with(5, 500, &box_ladder);
    let mut settings = deciding();
    settings.budgets.entry_gate = Money::from_units(five_level_best(&snapshot));
    with_twenty_levels(&mut snapshot, 50 * 100_000);

    let outcome = pass(&snapshot, &settings);

    assert!(outcome.proposals.is_empty());
    assert!(outcome.deep.short > 0);
}

#[test]
fn a_box_without_four_twenty_level_books_waits_on_the_five_level_feed_when_it_decides() {
    let snapshot = snapshot_with(5, 500, &box_ladder);

    let outcome = pass(&snapshot, &deciding());

    assert!(
        outcome.proposals.is_empty(),
        "Dhan's quote never sees it yet"
    );
    assert!(outcome.deep.waiting > 0);
    assert!(
        outcome
            .watch
            .iter()
            .any(|watched| watched.rank == WatchRank::Qualifying),
        "it is still watched, so its 20-level books are asked for"
    );
}
