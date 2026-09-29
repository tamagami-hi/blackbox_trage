use super::*;
use crate::dhan::depth_packets::DEEP_LEVELS;

fn levels(from_units: i64, step_units: i64) -> DeepLevels {
    std::array::from_fn(|at| DepthSide {
        price_units: Some(from_units + step_units * at as i64),
        quantity: 75,
        orders: 1,
    })
}

const STAMP: Stamp = Stamp {
    monotonic_us: 1_000,
    generation: 1,
};

#[test]
fn a_bid_update_replaces_the_bids_and_leaves_the_asks_untouched() {
    let asked = DeepBook::empty(7).updated(DeepSide::Ask, levels(500_000, 5_000), STAMP);

    let both = asked.updated(DeepSide::Bid, levels(495_000, -5_000), STAMP);

    assert_eq!(
        both.asks, asked.asks,
        "a bid packet must not touch the asks"
    );
    assert_eq!(both.bids[0].price_units, Some(495_000));
    assert_eq!(both.bids[DEEP_LEVELS - 1].price_units, Some(400_000));
    assert!(both.bid_at.is_live(1) && both.ask_at.is_live(1));
    assert_eq!(both.revision, 2);
}

#[test]
fn a_book_with_one_side_received_is_half_known_not_live() {
    let book = DeepBook::empty(7).updated(DeepSide::Bid, levels(495_000, -5_000), STAMP);

    assert!(book.bid_at.is_live(1));
    assert!(
        !book.ask_at.ever_received(),
        "the ask side never arrived, so it must not read as known"
    );
}
