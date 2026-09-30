use super::*;

use std::time::Duration;

use crate::dhan::feed_packets::DepthSide;

fn levels(quantity: u32) -> DeepLevels {
    let mut levels = [DepthSide::default(); crate::dhan::depth_packets::DEEP_LEVELS];
    levels[0] = DepthSide {
        price_units: Some(10_000),
        quantity,
        orders: 1,
    };
    levels
}

fn frame(side: DeepSide, quantity: u32) -> DeepFrame {
    DeepFrame {
        packets: vec![DeepPacket {
            segment: ExchangeSegment::NseFno,
            security_id: 43_492,
            side,
            levels: levels(quantity),
        }],
        ..DeepFrame::default()
    }
}

#[test]
fn only_the_newest_side_of_a_book_waits_and_the_rest_are_counted_superseded() {
    let waiting = Waiting::default();
    let first = Instant::now();
    waiting.offer(frame(DeepSide::Bid, 100), first);
    waiting.offer(
        frame(DeepSide::Bid, 200),
        first + Duration::from_millis(500),
    );
    waiting.offer(frame(DeepSide::Bid, 300), first + Duration::from_secs(3));
    waiting.offer(frame(DeepSide::Ask, 900), first + Duration::from_secs(3));

    assert_eq!(
        waiting.waiting(),
        2,
        "a whole side arrives in one packet, so the store holds one per contract and side"
    );

    let taken = waiting.take();
    assert_eq!(taken.superseded, 2, "the two older bid sides were replaced");
    let bid = taken
        .packets
        .iter()
        .find(|(sided, _)| sided.side == DeepSide::Bid)
        .expect("the bid side waited");
    assert_eq!(
        bid.1.levels[0].quantity, 300,
        "the book the frame loop applies is the newest Dhan sent, not the oldest of the gap"
    );
    assert_eq!(
        bid.1.at,
        first + Duration::from_secs(3),
        "a packet carries the time it arrived, so a book's age is its own, not the apply time's"
    );
    assert_eq!(waiting.waiting(), 0, "taking empties the store");
    assert_eq!(waiting.take().superseded, 0);
}

#[tokio::test]
async fn the_frame_loop_wakes_on_the_first_packet_and_at_once_when_one_already_waits() {
    let waiting = Waiting::default();
    waiting.offer(frame(DeepSide::Bid, 100), Instant::now());
    tokio::time::timeout(Duration::from_millis(50), waiting.ready())
        .await
        .expect("a packet already waiting needs no notification");

    let taken = waiting.take();
    assert_eq!(taken.packets.len(), 1);
    assert!(
        tokio::time::timeout(Duration::from_millis(50), waiting.ready())
            .await
            .is_err(),
        "an empty store waits rather than spinning the frame loop"
    );
}

#[test]
fn a_frames_refused_packets_are_counted_even_when_it_carries_no_book() {
    let waiting = Waiting::default();
    waiting.offer(
        DeepFrame {
            malformed: 2,
            length_mismatch: 1,
            unordered: 3,
            unknown_segment: 1,
            unsupported: 1,
            ..DeepFrame::default()
        },
        Instant::now(),
    );

    let taken = waiting.take();
    assert_eq!(taken.counts.malformed, 2);
    assert_eq!(taken.counts.length_mismatch, 1);
    assert_eq!(taken.counts.unordered, 3);
    assert_eq!(
        (taken.counts.unknown_segment, taken.counts.unsupported),
        (1, 1),
        "each fault keeps its own count, so the console can name the one Dhan sent (FEED-13)"
    );
    assert!(taken.packets.is_empty());
}
