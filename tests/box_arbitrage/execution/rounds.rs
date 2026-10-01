use super::*;

use crate::dhan::feed_packets::{DepthLevel, DepthSide};

const BOX: u32 = 100;
const LONG_ENTRY: [Side; BOX_LEGS] = [Side::Buy, Side::Sell, Side::Buy, Side::Sell];
const SHORT_ENTRY: [Side; BOX_LEGS] = [Side::Sell, Side::Buy, Side::Sell, Side::Buy];

fn flat(sides: [Side; BOX_LEGS]) -> [LegView; BOX_LEGS] {
    sides.map(|side| LegView {
        side,
        held: 0,
        remaining: BOX,
        working: false,
        sendable: true,
        failed: false,
        available: u64::from(BOX),
    })
}

fn filled(leg: &mut LegView) {
    leg.held = BOX;
    leg.remaining = 0;
    leg.sendable = false;
}

fn failed(leg: &mut LegView, sendable: bool) {
    leg.failed = true;
    leg.sendable = sendable;
}

fn closing(sides: [Side; BOX_LEGS], held: [u32; BOX_LEGS]) -> [LegView; BOX_LEGS] {
    std::array::from_fn(|at| LegView {
        side: sides[at].reversed(),
        held: held[at],
        remaining: held[at],
        working: false,
        sendable: held[at] > 0,
        failed: false,
        available: u64::from(BOX),
    })
}

fn sold_off(leg: &mut LegView) {
    leg.held = 0;
    leg.remaining = 0;
    leg.sendable = false;
}

#[test]
fn an_entry_starts_with_both_buys_and_no_sell() {
    assert_eq!(round(&flat(LONG_ENTRY), Phase::Opening), vec![0, 2]);
    assert_eq!(
        round(&flat(SHORT_ENTRY), Phase::Opening),
        vec![1, 3],
        "a short box buys the K2 call and the K1 put first"
    );
}

#[test]
fn a_filled_long_frees_its_own_cover_while_the_other_type_waits() {
    let mut legs = flat(LONG_ENTRY);
    filled(&mut legs[0]);
    failed(&mut legs[2], false);

    assert_eq!(
        round(&legs, Phase::Opening),
        vec![1],
        "the K1 call filled, so the K2 call sale that covers it goes; the K1 put sale waits for \
         the K2 put"
    );
}

#[test]
fn a_short_waits_for_its_long_to_fill_in_full() {
    let mut legs = flat(LONG_ENTRY);
    legs[0].held = BOX / 2;
    legs[0].remaining = BOX / 2;
    legs[0].sendable = false;
    legs[2].working = true;

    assert!(
        round(&legs, Phase::Opening).is_empty(),
        "half the K1 call covers only half the K2 call sale, and a sale goes for its whole \
         quantity"
    );
}

#[test]
fn two_legs_of_one_strike_are_never_in_flight_together() {
    let mut legs = flat(LONG_ENTRY);
    filled(&mut legs[0]);
    failed(&mut legs[2], true);

    assert_eq!(
        round(&legs, Phase::Opening),
        vec![1],
        "the K2 put retry and the K2 call sale share a strike: the cover goes, the retry waits"
    );

    legs[1].working = true;
    assert!(
        round(&legs, Phase::Opening).is_empty(),
        "while the K2 call sale works, nothing else at K2 goes"
    );
}

#[test]
fn a_leg_that_just_failed_yields_its_strike_to_the_other_leg_there() {
    let mut legs = closing(LONG_ENTRY, [BOX, BOX, BOX, 0]);
    failed(&mut legs[2], true);

    assert_eq!(
        round(&legs, Phase::Closing),
        vec![1],
        "the K2 put sale failed, so the K2 call buy-back takes the strike this round"
    );
}

#[test]
fn an_exit_buys_back_both_shorts_then_sells_each_long_its_short_no_longer_needs() {
    let mut legs = closing(LONG_ENTRY, [BOX; BOX_LEGS]);
    assert_eq!(round(&legs, Phase::Closing), vec![1, 3]);

    sold_off(&mut legs[1]);
    failed(&mut legs[3], false);
    assert_eq!(
        round(&legs, Phase::Closing),
        vec![0],
        "the K2 call is bought back, so the K1 call sells; the K2 put still covers the K1 put \
         short"
    );
}

#[test]
fn an_unwind_sells_the_excess_long_first_then_each_short_then_its_long() {
    let mut legs = closing(LONG_ENTRY, [BOX, BOX, BOX, 0]);
    assert_eq!(
        round(&legs, Phase::Closing),
        vec![2],
        "the K2 put covers nothing, so it sells first; it shares K2 with the call buy-back"
    );

    sold_off(&mut legs[2]);
    assert_eq!(round(&legs, Phase::Closing), vec![1]);

    sold_off(&mut legs[1]);
    assert_eq!(round(&legs, Phase::Closing), vec![0]);
}

#[test]
fn no_long_is_sold_while_it_still_covers_a_short() {
    let legs = closing(SHORT_ENTRY, [BOX; BOX_LEGS]);
    let sent = round(&legs, Phase::Closing);

    assert_eq!(
        sent,
        vec![0, 2],
        "a short box buys back its K1 call and K2 put first"
    );
    assert!(
        sent.iter().all(|at| legs[*at].side == Side::Buy),
        "no long goes before its short is bought back"
    );
}

#[test]
fn the_harder_leg_is_placed_first() {
    let mut legs = flat(LONG_ENTRY);
    legs[2].available = u64::from(BOX) / 2;

    assert_eq!(
        round(&legs, Phase::Opening),
        vec![2, 0],
        "the K2 put's book offers half the units it needs, so it goes first"
    );
}

#[test]
fn units_within_a_limit_count_only_the_levels_a_limit_reaches() {
    let level = |bid: i64, ask: i64, quantity: u32| DepthLevel {
        bid: DepthSide {
            price_units: Some(bid),
            quantity,
            orders: 1,
        },
        ask: DepthSide {
            price_units: Some(ask),
            quantity,
            orders: 1,
        },
    };
    let mut depth: crate::dhan::feed_packets::Depth = Default::default();
    depth[0] = level(100, 101, 10);
    depth[1] = level(99, 102, 20);
    depth[2] = level(98, 103, 40);

    assert_eq!(within_limit(&depth, Side::Buy, 102), 30);
    assert_eq!(within_limit(&depth, Side::Sell, 99), 30);
    assert_eq!(within_limit(&depth, Side::Buy, 100), 0);
}
