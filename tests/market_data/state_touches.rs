use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use super::*;
use crate::dhan::depth_packets::{DeepFrame, DeepLevels, DeepPacket, DeepSide};
use crate::dhan::depth_waiting::Waiting;
use crate::dhan::feed_packets::{DepthSide, decode_frame};
use crate::dhan::instruments::segments::ExchangeSegment;
use crate::market_data::state::tests::{fixture, full, nifty_call};

const FLAT: usize = 3;

fn compared(origin: Instant) -> Touches {
    let mut touches = Touches::sized(8);
    touches.timed_from(origin);
    touches.begin(FLAT, [Some(100), Some(110)], [Some(100), Some(110)]);
    touches
}

fn main_bid(touches: &mut Touches, price: i64, at_us: u64) {
    touches.main_book(FLAT, [Some(price), Some(110)], at_us);
}

fn depth_bid(touches: &mut Touches, origin: Instant, price: i64, at_us: u64) {
    touches.depth_side(
        FLAT,
        BID,
        Some(price),
        origin + Duration::from_micros(at_us),
    );
}

fn tally(touches: &mut Touches) -> TouchTally {
    let mut counted = TouchTally::default();
    touches.drain(|tally| counted = tally.clone());
    counted
}

#[test]
fn a_lead_is_measured_with_its_sign() {
    let origin = Instant::now();
    let mut touches = compared(origin);

    main_bid(&mut touches, 101, 1_000);
    depth_bid(&mut touches, origin, 101, 4_000);
    depth_bid(&mut touches, origin, 102, 5_000);
    main_bid(&mut touches, 102, 5_500);

    let counted = tally(&mut touches);
    assert_eq!(
        counted.leads_us,
        vec![-3_000, 500],
        "the main feed showed 101 three milliseconds first, so the 20-level feed trailed; it \
         showed 102 half a millisecond first, so it led"
    );
    assert_eq!(
        (counted.depth_touches, counted.main_touches, counted.matched),
        (2, 2, 2)
    );
}

#[test]
fn a_touch_one_feed_skipped_is_counted_missed_once_it_leaves_the_window() {
    let origin = Instant::now();
    let mut touches = compared(origin);
    main_bid(&mut touches, 101, 1_000);
    depth_bid(&mut touches, origin, 102, 2_000);
    main_bid(&mut touches, 102, 2_100);
    for (step, price) in (103..=116).enumerate() {
        let at_us = 3_000 + step as u64 * 1_000;
        main_bid(&mut touches, price, at_us);
        depth_bid(&mut touches, origin, price, at_us + 100);
    }
    assert_eq!(
        tally(&mut touches).missed_by_depth,
        0,
        "101 is still one of the main feed's last 16 touches"
    );

    main_bid(&mut touches, 117, 30_000);
    let counted = tally(&mut touches);
    assert_eq!(
        counted.missed_by_depth, 1,
        "the 20-level feed went from 100 straight to 102, and 101 has now left the window"
    );
    assert_eq!(counted.missed_by_main, 0);
}

#[test]
fn a_price_seen_again_later_is_not_matched_to_a_touch_the_feeds_have_moved_past() {
    let origin = Instant::now();
    let mut touches = compared(origin);
    depth_bid(&mut touches, origin, 99, 1_000);
    depth_bid(&mut touches, origin, 101, 2_000);
    main_bid(&mut touches, 101, 3_000);
    main_bid(&mut touches, 99, 10_000_000);

    let counted = tally(&mut touches);
    assert_eq!(
        counted.leads_us,
        vec![1_000],
        "both feeds had moved on to 101, so the main feed's 99 ten seconds later is a new touch, \
         not one the 20-level feed led by ten seconds"
    );
}

#[test]
fn a_repeated_price_is_no_touch_change() {
    let origin = Instant::now();
    let mut touches = compared(origin);
    main_bid(&mut touches, 100, 1_000);
    depth_bid(&mut touches, origin, 100, 1_200);

    let counted = tally(&mut touches);
    assert_eq!((counted.main_updates, counted.depth_updates), (1, 1));
    assert_eq!(
        (counted.main_touches, counted.depth_touches),
        (0, 0),
        "both feeds began at 100; a quantity moving under it is not a touch change"
    );
}

fn levels(from_units: i64, step_units: i64) -> DeepLevels {
    std::array::from_fn(|at| DepthSide {
        price_units: Some(from_units + step_units * at as i64),
        quantity: 75 * (at as u32 + 1),
        orders: 1,
    })
}

fn deep(security_id: i32, side: DeepSide, levels: DeepLevels) -> DeepFrame {
    DeepFrame {
        packets: vec![DeepPacket {
            segment: ExchangeSegment::NseFno,
            security_id,
            side,
            levels,
        }],
        ..DeepFrame::default()
    }
}

#[test]
fn the_feeds_are_compared_only_while_both_books_are_live() {
    let mut built = fixture(&[("NIFTY", 25_000), ("BANKNIFTY", 55_000)]);
    built.state.begin_generation();
    let origin = Instant::now();
    built.state.timed_from(origin);
    let target = nifty_call(&built.state, 25_100);
    built
        .state
        .watch_deep(&BTreeSet::from([(ExchangeSegment::NseFno, target)]));
    let waiting = Waiting::default();
    let now = Instant::now();
    waiting.offer(deep(target, DeepSide::Bid, levels(10_200_000, -5_000)), now);
    waiting.offer(deep(target, DeepSide::Ask, levels(10_210_000, 5_000)), now);
    built.state.apply_deep(waiting.take(), 1_790_000_000);
    assert_eq!(
        built.state.coverage().deep_compared,
        0,
        "the 20-level book is live but the main feed has not shown this contract yet"
    );

    let frame = decode_frame(&full(target, 102.5, 102.0, 1_500));
    built.state.apply_frame(&frame, 10_000, &mut Vec::new());
    assert_eq!(built.state.coverage().deep_compared, 1);
    built.state.apply_frame(&frame, 11_000, &mut Vec::new());
    let mut counted = TouchTally::default();
    built.state.drain_touches(|tally| counted = tally.clone());
    assert_eq!(
        counted.main_updates, 1,
        "the book that began the comparison is its baseline; the next one is counted"
    );

    built.state.begin_generation();
    assert_eq!(
        built.state.coverage().deep_compared,
        0,
        "a main-feed reconnect leaves the 20-level book live, but the main book is not until its \
         next packet, so the comparison waits"
    );
}
