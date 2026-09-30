use super::*;
use crate::box_arbitrage::execution::orders::Pricing;
use crate::box_arbitrage::execution::synthetic::entry_book;
use crate::box_arbitrage::execution::walkthrough::order;
use crate::box_arbitrage::margin::confirm::confirm_entry;
use crate::box_arbitrage::margin::poll::QuotedLeg;
use crate::box_arbitrage::strategy::box_math::{Direction, EntryBudgets};
use crate::box_arbitrage::watcher::outcome::WatchRank;
use crate::box_arbitrage::watcher::support::{box_ladder, snapshot_with};
use crate::common::fees::DHAN_NSE_OPTIONS;
use crate::common::money::Quantity;

const NOW_MS: i64 = 1_790_000_000_000;

#[test]
fn a_box_is_priced_at_the_quote_exactly_as_the_pre_trade_stage_prices_its_entry() {
    let mut placed = order(&entry_book()).expect("the fixture prices");
    placed.budgets.entry_gate = Money::from_rupees(-1_000_000);
    let books = entry_book().map(|leg| leg.depth);
    let proposal = &placed.proposal;
    let ask = WatchAsk {
        direction: proposal.direction,
        width_units: proposal.width_units,
        quantity: proposal.quantity,
        budgets: placed.budgets,
        legs_at: [0; BOX_LEGS],
        pricing: placed.quoting.pricing,
    };

    let at_quote = net_at(&ask, &books, &placed.card).expect("the quote fills every leg");
    let confirmed = confirm_entry(placed, &books).expect("clears a gate of minus a million");

    assert_eq!(at_quote, confirmed.proposal.expected_net);
}

fn watched(snapshot: &EvaluationSnapshot, gate_rupees: i64) -> WatchBox {
    let strikes = &snapshot.underlyings[0].strikes;
    let (lower, upper) = (strikes[0], strikes[2]);
    let legs_at = [lower.call, upper.call, upper.put, lower.put];
    WatchBox {
        contract_ids: legs_at.map(|at| snapshot.contracts[at].security_id),
        rank: WatchRank::Qualifying,
        ask: WatchAsk {
            direction: Direction::Long,
            width_units: upper.strike_units - lower.strike_units,
            quantity: Quantity::from_units(50).expect("50"),
            budgets: EntryBudgets {
                entry_slippage: Money::ZERO,
                exit_slippage: Money::ZERO,
                safety_buffer: Money::ZERO,
                entry_gate: Money::from_rupees(gate_rupees),
            },
            legs_at,
            pricing: Pricing::Depth { pad_percent: 10 },
        },
    }
}

fn quoted_at(snapshot: &EvaluationSnapshot, held: &WatchBox, at_ms: i64) -> QuotedLegs {
    held.contract_ids
        .iter()
        .zip(held.ask.legs_at)
        .map(|(id, at)| {
            let depth = snapshot.contracts[at].depth;
            (*id, QuotedLeg { depth, at_ms })
        })
        .collect()
}

fn sieve<'sieve>(
    snapshot: &'sieve EvaluationSnapshot,
    quoted: &'sieve QuotedLegs,
    now_ms: i64,
) -> Sieve<'sieve> {
    Sieve {
        snapshot,
        quoted,
        card: &DHAN_NSE_OPTIONS,
        near_percent: None,
        now_ms,
    }
}

#[test]
fn a_box_waits_for_a_quote_taken_after_it_was_asked_then_is_promoted_while_it_stays_listed() {
    let snapshot = snapshot_with(5, 500, &box_ladder);
    let held = watched(&snapshot, -1_000_000);
    let mut promotions = Promotions::default();
    let stale = quoted_at(&snapshot, &held, NOW_MS - 1);

    let asked = promotions.sift(vec![held], &sieve(&snapshot, &stale, NOW_MS));
    assert!(
        asked.promoted.is_empty(),
        "a quote from before the ask proves nothing"
    );
    assert_eq!(asked.asked, vec![held.contract_ids]);
    assert_eq!(asked.counts.waiting, 1);

    let fresh = quoted_at(&snapshot, &held, NOW_MS);
    let promoted = promotions.sift(vec![held], &sieve(&snapshot, &fresh, NOW_MS + 1_200));
    assert_eq!(promoted.promoted.len(), 1);
    assert!(promoted.asked.is_empty());
    assert_eq!(promoted.counts.promoted, 1);

    let kept = promotions.sift(
        vec![held],
        &sieve(&snapshot, &QuotedLegs::new(), NOW_MS + 5_000),
    );
    assert_eq!(
        kept.promoted.len(),
        1,
        "no second quote while it stays listed"
    );

    let gone = promotions.sift(Vec::new(), &sieve(&snapshot, &fresh, NOW_MS + 6_000));
    assert_eq!(gone.counts.promoted, 0);
    let back = promotions.sift(vec![held], &sieve(&snapshot, &fresh, NOW_MS + 7_000));
    assert_eq!(
        back.asked,
        vec![held.contract_ids],
        "a box that left is quoted again"
    );
}

#[test]
fn a_box_the_quote_refuses_is_refuted_and_not_asked_again_until_its_feed_book_moves() {
    let mut snapshot = snapshot_with(5, 500, &box_ladder);
    let held = watched(&snapshot, 1_000_000);
    let mut promotions = Promotions::default();
    let _ = promotions.sift(vec![held], &sieve(&snapshot, &QuotedLegs::new(), NOW_MS));
    let fresh = quoted_at(&snapshot, &held, NOW_MS);

    let refused = promotions.sift(vec![held], &sieve(&snapshot, &fresh, NOW_MS + 1_200));

    assert!(refused.promoted.is_empty());
    assert_eq!(refused.refusals.len(), 1);
    let refusal = &refused.refusals[0];
    assert_eq!(
        refusal.refused,
        crate::box_arbitrage::execution::orders::Refused::Promotion
    );
    assert_eq!(refusal.refutation.security_ids, held.contract_ids);
    assert_eq!(refused.counts.refused, 1);

    let held_back = promotions.sift(vec![held], &sieve(&snapshot, &fresh, NOW_MS + 2_400));
    assert!(
        held_back.asked.is_empty(),
        "the same stale book is not quoted again"
    );

    for at in held.ask.legs_at {
        snapshot.contracts[at].book_revision += 1;
    }
    let moved = promotions.sift(vec![held], &sieve(&snapshot, &fresh, NOW_MS + 3_600));
    assert_eq!(
        moved.asked,
        vec![held.contract_ids],
        "a new book earns a fresh quote"
    );
}
