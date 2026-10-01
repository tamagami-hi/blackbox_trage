use super::live::{live_bench, read_of};
use super::retrying::{thin_order, waiting};
use super::*;
use crate::box_arbitrage::execution::boxes::BoxState;
use crate::box_arbitrage::execution::share::UnconfirmedBox;
use crate::box_arbitrage::execution::support::broker_says;
use crate::box_arbitrage::watcher::pending::{Settling, Shares, Unconfirmed};
use crate::box_arbitrage::watcher::support::{Ladder, quote, snapshot_with};
use crate::dhan::feed_packets::Depth;
use crate::dhan::instruments::master::OptionType;
use crate::dhan::orders::reply::Status;
use crate::market_data::snapshot::EvaluationSnapshot;

const SHARES: Shares = Shares {
    retry_percent: 90,
    poll_percent: 80,
    rewind_percent: 10,
};
const KINDS: [OptionType; BOX_LEGS] = [
    OptionType::Call,
    OptionType::Call,
    OptionType::Put,
    OptionType::Put,
];

const AGAINST_RUPEES: i64 = 20;

fn feed_where_leg_bids(leg: usize, bid_rupees: i64) -> EvaluationSnapshot {
    quotes_where(leg, bid_rupees, 0)
}

fn collapsed_where_leg_bids(leg: usize, bid_rupees: i64) -> EvaluationSnapshot {
    quotes_where(leg, bid_rupees, AGAINST_RUPEES)
}

fn quotes_where(leg: usize, bid_rupees: i64, others_against: i64) -> EvaluationSnapshot {
    let book = entry_book();
    let mut depths: [Depth; BOX_LEGS] = std::array::from_fn(|at| book[at].depth);
    for (at, depth) in depths.iter_mut().enumerate() {
        if at == leg {
            continue;
        }
        for resting in depth.iter_mut() {
            resting.bid.price_units = resting
                .bid
                .price_units
                .map(|units| units - others_against * 100_000);
            resting.ask.price_units = resting
                .ask
                .price_units
                .map(|units| units + others_against * 100_000);
        }
    }
    for (level, resting) in depths[leg].iter_mut().take(2).enumerate() {
        resting.bid.price_units = Some((bid_rupees - level as i64) * 100_000);
    }
    let mut snapshot = snapshot_with(1, 1, &|_| Ladder {
        call_bid: 1,
        call_ask: 2,
        put_bid: 1,
        put_ask: 2,
    });
    let ids = identity().security_ids;
    snapshot.contracts = (0..BOX_LEGS)
        .map(|at| quote(0, KINDS[at], depths[at], ids[at]))
        .collect();
    snapshot
}

fn judged(held: &UnconfirmedBox, feed: &EvaluationSnapshot) -> Vec<Command> {
    let quoted = crate::box_arbitrage::watcher::support::quoted_legs(feed, held.opened_at_ms);
    Unconfirmed::default()
        .assess(
            &quoted,
            std::slice::from_ref(held),
            SHARES,
            held.opened_at_ms,
        )
        .into_iter()
        .filter_map(|settling| match settling {
            Settling::Rewind(intent, reason) => Some(Command::Rewind(intent, reason)),
            Settling::Retry(order) => Some(Command::Retry(order)),
            Settling::Verify(_) => None,
        })
        .collect()
}

fn the_fail_safe(commands: &[Command]) -> Option<Money> {
    match commands {
        [
            Command::Rewind(
                _,
                crate::box_arbitrage::execution::rewind::RewindReason::FailSafe { loss, .. },
            ),
        ] => Some(*loss),
        _ => None,
    }
}

#[tokio::test]
async fn a_paper_partial_entry_whose_filled_legs_fall_past_its_expected_net_is_rewound_at_once() {
    let mut bench = bench().await;
    bench
        .executioner
        .accept(Command::Enter(Box::new(thin_order(2))))
        .await;
    let held = waiting(&mut bench);
    assert!(held.awaiting_retry);
    let retried = bench.executioner.report().stats.retries;

    let at_entry = judged(&held, &feed_where_leg_bids(0, 349));
    assert!(
        matches!(at_entry.as_slice(), [Command::Retry(_)]),
        "at the entry book the filled legs lose less than the box nets, so it retries: \
         {at_entry:?}"
    );

    let fallen = judged(&held, &collapsed_where_leg_bids(0, 330));
    let loss = the_fail_safe(&fallen).expect("the lower call fell ₹19 on 100 units");
    assert!(loss > held.expected_net);
    for command in fallen {
        bench.executioner.accept(command).await;
    }

    let stats = bench.executioner.report().stats;
    assert_eq!(stats.rewinds, 1);
    assert_eq!(stats.rewinds_fail_safe, 1);
    assert_eq!(stats.entries_aborted, 1);
    assert_eq!(
        stats.retries, retried,
        "the missing leg is never placed again"
    );
    let rewound = bench
        .executioner
        .book
        .get(&held.intent)
        .expect("the box is on the book");
    assert_eq!(rewound.state, BoxState::NeedsIntervention);
    let detail = rewound.detail.clone().unwrap_or_default();
    assert!(detail.starts_with("fail-safe:"), "{detail}");
    assert!(
        detail.contains(&format_rupees(loss)) && detail.contains(&format_rupees(held.expected_net)),
        "the journal names the loss it stopped and the net it was measured against: {detail}"
    );
    assert_eq!(
        bench.exposure.borrow_and_update().residual.len(),
        1,
        "what filled is unwound without asking"
    );
}

#[tokio::test]
async fn a_live_partial_entry_on_working_day_legs_is_rewound_by_the_fail_safe_and_its_open_buy_cancelled()
 {
    let (mut bench, venue) = live_bench().await;
    bench.executioner.accept(entry(&entry_book())).await;
    let buys = venue.placed();
    let (filled, open) = (&buys[0], &buys[1]);
    bench
        .executioner
        .accept(Command::BrokerUpdate(Box::new(broker_says(
            filled,
            Status::Traded,
            filled.quantity_units,
            Some(filled.limit_units),
        ))))
        .await;
    let held = waiting(&mut bench);
    assert!(
        !held.awaiting_retry,
        "the other buy is still working on the day's validity"
    );
    let filled_leg = identity()
        .security_ids
        .iter()
        .position(|id| *id == filled.security_id)
        .expect("the filled buy is one of the box's legs");

    let fallen = judged(&held, &collapsed_where_leg_bids(filled_leg, 300));
    let loss = the_fail_safe(&fallen).expect(
        "a fall to 300 on the bought leg is more than the box nets at Dhan's quote, and the legs \
         still needed no longer finish it",
    );
    venue.answer_read(read_of(open, Status::Cancelled, 0, None));
    for command in fallen {
        bench.executioner.accept(command).await;
    }

    assert_eq!(
        venue.cancelled.lock().expect("unpoisoned").len(),
        1,
        "the buy still working is cancelled, and no sell was ever sent"
    );
    let stats = bench.executioner.report().stats;
    assert_eq!(stats.rewinds_fail_safe, 1);
    assert_eq!(stats.entries_aborted, 1);
    let rewound = bench
        .executioner
        .book
        .get(&held.intent)
        .expect("the box is on the book");
    assert_eq!(rewound.state, BoxState::NeedsIntervention);
    assert!(rewound.detail.as_deref().is_some_and(
        |detail| detail.starts_with("fail-safe:") && detail.contains(&format_rupees(loss))
    ));
    drop(bench.scratch);
}
