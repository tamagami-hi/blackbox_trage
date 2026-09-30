use super::*;
use crate::box_arbitrage::watcher::outcome::WatchAsk;

fn asked() -> WatchAsk {
    WatchAsk {
        direction: crate::box_arbitrage::strategy::box_math::Direction::Long,
        width_units: 1,
        quantity: crate::common::money::Quantity::from_units(1).expect("one"),
        budgets: crate::box_arbitrage::strategy::box_math::EntryBudgets {
            entry_slippage: Money::ZERO,
            exit_slippage: Money::ZERO,
            safety_buffer: Money::ZERO,
            entry_gate: Money::ZERO,
        },
        legs_at: [0; BOX_LEGS],
        pricing: crate::box_arbitrage::execution::orders::Pricing::Touch,
    }
}

fn near(id: i32, nearness_bp: i64) -> WatchBox {
    WatchBox {
        contract_ids: [id, id + 1, id + 2, id + 3],
        rank: WatchRank::Near { nearness_bp },
        ask: asked(),
    }
}

fn qualifying(id: i32) -> WatchBox {
    WatchBox {
        contract_ids: [id, id + 1, id + 2, id + 3],
        rank: WatchRank::Qualifying,
        ask: asked(),
    }
}

#[test]
fn qualifying_boxes_come_first_then_near_ones_by_nearness() {
    let mut list = Watchlist::default();

    let wanted = list.update(
        &[near(100, 8_500), qualifying(200), near(300, 9_500)],
        1_000,
        0,
        MAX_WATCHED_BOXES,
    );

    let first: Vec<&str> = wanted
        .ranked
        .iter()
        .step_by(4)
        .map(|want| want.instrument.security_id.as_str())
        .collect();
    assert_eq!(first, vec!["200", "300", "100"]);
    assert_eq!(
        wanted.ranked[0].tier,
        Tier::Qualifying,
        "a qualifying box outranks a near one when a socket has to give way"
    );
    assert_eq!(wanted.ranked[4].tier, Tier::Near);
    assert_eq!(wanted.beyond_the_cap, 0);
}

#[test]
fn a_box_lingers_for_the_set_time_after_it_was_last_near_then_leaves() {
    let mut list = Watchlist::default();
    list.update(&[near(100, 9_000)], 1_000, 5_000, MAX_WATCHED_BOXES);

    assert_eq!(
        list.update(&[], 6_000, 5_000, MAX_WATCHED_BOXES)
            .ranked
            .len(),
        4,
        "still inside the linger"
    );
    assert!(
        list.update(&[], 6_001, 5_000, MAX_WATCHED_BOXES)
            .ranked
            .is_empty(),
        "past it, the box leaves"
    );
}

#[test]
fn the_watchlist_never_asks_for_more_than_the_depth_feed_can_carry() {
    let mut list = Watchlist::default();
    let many: Vec<WatchBox> = (0..100)
        .map(|at| near(at * 10, 8_000 + i64::from(at)))
        .collect();

    let wanted = list.update(&many, 1_000, 5_000, MAX_WATCHED_BOXES);

    assert_eq!(wanted.ranked.len(), MAX_WATCHED_BOXES * BOX_LEGS);
}

#[test]
fn the_demand_the_cap_hides_is_published_so_a_socket_can_open_for_it() {
    let mut list = Watchlist::default();
    let many: Vec<WatchBox> = (0..30)
        .map(|at| near(at * 10, 8_000 + i64::from(at)))
        .collect();

    let wanted = list.update(&many, 1_000, 5_000, 25);

    assert_eq!(
        wanted.ranked.len(),
        100,
        "two open sockets carry a hundred contracts, so that is what is subscribed"
    );
    assert_eq!(
        wanted.beyond_the_cap, 20,
        "the five boxes the cap hid are still demand: counted before any cap, they open the third \
         socket instead of being invisible"
    );
}

#[test]
fn a_bounded_near_list_keeps_the_nearest_when_it_is_full() {
    let mut list = NearList::default();
    for at in 0..(MAX_WATCHED_BOXES as i32 + 10) {
        list.offer(near(at * 10, 8_000 + i64::from(at)));
    }

    let ranked = list.ranked();

    assert_eq!(ranked.len(), MAX_WATCHED_BOXES);
    assert_eq!(
        ranked[0].rank,
        WatchRank::Near {
            nearness_bp: 8_000 + MAX_WATCHED_BOXES as i64 + 9
        },
        "the nearest box leads"
    );
    assert!(
        ranked.iter().all(
            |held| matches!(held.rank, WatchRank::Near { nearness_bp } if nearness_bp >= 8_010)
        ),
        "the ten farthest were displaced"
    );
}
