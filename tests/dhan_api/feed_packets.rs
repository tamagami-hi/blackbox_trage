use super::*;
use crate::dhan_api::instruments::master::to_price_units;

const NIFTY_SPOT: i32 = 13;
const OPTION_ID: i32 = 65_461;
const IDX_I: u8 = 0;
const NSE_FNO: u8 = 2;

fn header(code: u8, length: usize, segment: u8, security_id: i32) -> Vec<u8> {
    let mut bytes = vec![code];
    bytes.extend_from_slice(&(length as i16).to_le_bytes());
    bytes.push(segment);
    bytes.extend_from_slice(&security_id.to_le_bytes());
    bytes
}

fn ticker(security_id: i32, price: f32, last_trade_at: i32) -> Vec<u8> {
    let mut bytes = header(2, TICKER_BYTES, IDX_I, security_id);
    bytes.extend_from_slice(&price.to_le_bytes());
    bytes.extend_from_slice(&last_trade_at.to_le_bytes());
    bytes
}

fn quote_head_bytes(last_price: f32) -> Vec<u8> {
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&last_price.to_le_bytes());
    bytes.extend_from_slice(&75i16.to_le_bytes());
    bytes.extend_from_slice(&1_700_000_111i32.to_le_bytes());
    bytes.extend_from_slice(&101.5f32.to_le_bytes());
    bytes.extend_from_slice(&480_000i32.to_le_bytes());
    bytes.extend_from_slice(&12_345i32.to_le_bytes());
    bytes.extend_from_slice(&23_456i32.to_le_bytes());
    bytes
}

fn day_bytes() -> Vec<u8> {
    let mut bytes = Vec::new();
    for value in [98.0f32, 99.0, 104.25, 97.75] {
        bytes.extend_from_slice(&value.to_le_bytes());
    }
    bytes
}

const ABSENT_PRICE: f32 = 0.0;

fn ordered_prices() -> [(f32, f32); DEPTH_LEVELS] {
    [
        (100.00, 100.10),
        (99.95, 100.15),
        (99.90, 100.20),
        (99.85, 100.25),
        (99.80, 100.30),
    ]
}

fn depth_bytes_priced(prices: [(f32, f32); DEPTH_LEVELS]) -> Vec<u8> {
    let mut bytes = Vec::new();
    for (level, (bid, ask)) in prices.iter().enumerate() {
        let step = level as i32;
        bytes.extend_from_slice(&(1_200 + step * 100).to_le_bytes());
        bytes.extend_from_slice(&(900 + step * 100).to_le_bytes());
        bytes.extend_from_slice(&(7i16 + step as i16).to_le_bytes());
        bytes.extend_from_slice(&(4i16 + step as i16).to_le_bytes());
        bytes.extend_from_slice(&bid.to_le_bytes());
        bytes.extend_from_slice(&ask.to_le_bytes());
    }
    bytes
}

fn depth_bytes() -> Vec<u8> {
    depth_bytes_priced(ordered_prices())
}

fn full_with_depth(security_id: i32, last_price: f32, depth: &[u8]) -> Vec<u8> {
    let mut bytes = header(8, FULL_BYTES, NSE_FNO, security_id);
    bytes.extend_from_slice(&quote_head_bytes(last_price));
    bytes.extend_from_slice(&55_000i32.to_le_bytes());
    bytes.extend_from_slice(&61_000i32.to_le_bytes());
    bytes.extend_from_slice(&48_000i32.to_le_bytes());
    bytes.extend_from_slice(&day_bytes());
    bytes.extend_from_slice(depth);
    bytes
}

fn full(security_id: i32, last_price: f32) -> Vec<u8> {
    full_with_depth(security_id, last_price, &depth_bytes())
}

fn quote(security_id: i32, last_price: f32) -> Vec<u8> {
    let mut bytes = header(4, QUOTE_BYTES, NSE_FNO, security_id);
    bytes.extend_from_slice(&quote_head_bytes(last_price));
    bytes.extend_from_slice(&day_bytes());
    bytes
}

fn open_interest(security_id: i32, value: i32) -> Vec<u8> {
    let mut bytes = header(5, OPEN_INTEREST_BYTES, NSE_FNO, security_id);
    bytes.extend_from_slice(&value.to_le_bytes());
    bytes
}

fn previous_close(security_id: i32, close: f32, previous_oi: i32) -> Vec<u8> {
    let mut bytes = header(6, PREVIOUS_CLOSE_BYTES, NSE_FNO, security_id);
    bytes.extend_from_slice(&close.to_le_bytes());
    bytes.extend_from_slice(&previous_oi.to_le_bytes());
    bytes
}

fn units(price: f64) -> Option<i64> {
    to_price_units(price)
}

#[test]
fn every_documented_packet_is_exactly_the_length_the_protocol_states() {
    assert_eq!(ticker(NIFTY_SPOT, 1.0, 0).len(), TICKER_BYTES);
    assert_eq!(quote(OPTION_ID, 1.0).len(), QUOTE_BYTES);
    assert_eq!(open_interest(OPTION_ID, 1).len(), OPEN_INTEREST_BYTES);
    assert_eq!(
        previous_close(OPTION_ID, 1.0, 1).len(),
        PREVIOUS_CLOSE_BYTES
    );
    assert_eq!(full(OPTION_ID, 1.0).len(), FULL_BYTES);
}

#[test]
fn a_ticker_packet_yields_a_price_and_its_trade_time() {
    let frame = decode_frame(&ticker(NIFTY_SPOT, 24_812.35, 1_700_000_042));

    assert_eq!(frame.packets.len(), 1);
    assert_eq!(frame.packets[0].segment, ExchangeSegment::IdxI);
    assert_eq!(frame.packets[0].security_id, NIFTY_SPOT);
    match &frame.packets[0].payload {
        Payload::Ticker {
            last_price_units,
            last_trade_at,
        } => {
            assert_eq!(*last_price_units, Some(2_481_235_000));
            assert_eq!(*last_trade_at, 1_700_000_042);
        }
        other => panic!("expected a ticker payload, got {other:?}"),
    }
}

#[test]
fn a_full_packet_carries_every_depth_level_with_its_quantities_and_order_counts() {
    let frame = decode_frame(&full(OPTION_ID, 100.05));

    assert_eq!(frame.packets.len(), 1);
    let Payload::Full(book) = &frame.packets[0].payload else {
        panic!("expected a full payload");
    };
    let (quote, open_interest, depth) = (book.quote, book.open_interest, book.depth);

    assert_eq!(quote.last_quantity, 75);
    assert_eq!(quote.volume, 480_000);
    assert_eq!(quote.total_sell_quantity, 12_345);
    assert_eq!(quote.total_buy_quantity, 23_456);
    assert_eq!(quote.day.open_units, units(98.0));
    assert_eq!(quote.day.close_units, units(99.0));
    assert_eq!(quote.day.high_units, units(104.25));
    assert_eq!(quote.day.low_units, units(97.75));
    assert_eq!(open_interest.current, 55_000);
    assert_eq!(open_interest.day_high, 61_000);
    assert_eq!(open_interest.day_low, 48_000);

    assert_eq!(depth.len(), DEPTH_LEVELS);
    assert_eq!(depth[0].bid.quantity, 1_200);
    assert_eq!(depth[0].ask.quantity, 900);
    assert_eq!(depth[0].bid.orders, 7);
    assert_eq!(depth[0].ask.orders, 4);
    assert_eq!(depth[4].bid.quantity, 1_600);
    assert_eq!(depth[4].ask.quantity, 1_300);
    assert_eq!(depth[4].bid.orders, 11);
    assert_eq!(depth[4].ask.orders, 8);
    assert!(
        depth[0].bid.price_units < depth[0].ask.price_units,
        "the touch must not cross, or bid and ask are swapped in the layout"
    );
    assert!(depth.iter().all(|level| level.bid.is_available()));
}

#[test]
fn a_book_whose_levels_run_in_order_decodes_without_an_ordering_fault() {
    let frame = decode_frame(&full(OPTION_ID, 100.05));

    assert_eq!(frame.packets.len(), 1);
    assert_eq!(frame.depth_unordered, 0);
}

#[test]
fn a_book_whose_bids_stop_descending_is_refused_rather_than_priced() {
    let mut prices = ordered_prices();
    prices[3].0 = 100.05;
    let mut bytes = full_with_depth(OPTION_ID, 100.05, &depth_bytes_priced(prices));
    bytes.extend_from_slice(&ticker(NIFTY_SPOT, 24_800.0, 1));

    let frame = decode_frame(&bytes);

    assert_eq!(frame.depth_unordered, 1);
    assert_eq!(
        frame.packets.len(),
        1,
        "a refused book must not cost the packets behind it, so framing still advances by \
         the documented length"
    );
    assert_eq!(frame.packets[0].security_id, NIFTY_SPOT);
    assert_eq!(frame.malformed, 0);
}

#[test]
fn a_book_whose_asks_stop_ascending_is_refused_rather_than_priced() {
    let mut prices = ordered_prices();
    prices[2].1 = 100.05;

    let frame = decode_frame(&full_with_depth(
        OPTION_ID,
        100.05,
        &depth_bytes_priced(prices),
    ));

    assert!(
        frame.packets.is_empty(),
        "walking five levels in array order assumes they climb, so a book that does not \
         must never reach the evaluator"
    );
    assert_eq!(frame.depth_unordered, 1);
}

#[test]
fn absent_depth_levels_between_priced_ones_do_not_read_as_an_unordered_book() {
    let mut prices = ordered_prices();
    prices[1] = (ABSENT_PRICE, ABSENT_PRICE);
    prices[3].0 = ABSENT_PRICE;

    let frame = decode_frame(&full_with_depth(
        OPTION_ID,
        100.05,
        &depth_bytes_priced(prices),
    ));

    assert_eq!(
        frame.depth_unordered, 0,
        "a thin book is legitimate, and an empty level carries no price to compare"
    );
    assert_eq!(frame.packets.len(), 1);
    let Payload::Full(book) = &frame.packets[0].payload else {
        panic!("expected a full payload");
    };
    assert_eq!(book.depth[1].bid.price_units, None);
    assert_eq!(book.depth[1].ask.price_units, None);
    assert_eq!(book.depth[3].bid.price_units, None);
    assert_eq!(book.depth[4].bid.price_units, units(f64::from(99.80f32)));
}

#[test]
fn several_packets_in_one_frame_are_all_decoded() {
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&ticker(NIFTY_SPOT, 24_800.0, 1));
    bytes.extend_from_slice(&full(OPTION_ID, 100.0));
    bytes.extend_from_slice(&open_interest(OPTION_ID, 55_500));
    bytes.extend_from_slice(&ticker(25, 55_000.0, 2));

    let frame = decode_frame(&bytes);

    assert_eq!(
        frame.packets.len(),
        4,
        "walking the buffer by length is what makes a multi-packet frame readable"
    );
    assert_eq!(frame.malformed, 0);
    assert_eq!(
        frame
            .packets
            .iter()
            .map(|packet| packet.security_id)
            .collect::<Vec<_>>(),
        vec![NIFTY_SPOT, OPTION_ID, OPTION_ID, 25]
    );
}

#[test]
fn a_truncated_packet_is_counted_and_never_read_past_its_end() {
    let complete = full(OPTION_ID, 100.0);
    for cut in [1, 7, HEADER_BYTES + 1, FULL_BYTES - 1] {
        let frame = decode_frame(&complete[..cut]);
        assert!(
            frame.packets.is_empty(),
            "a {cut}-byte fragment must not decode into a record"
        );
        assert_eq!(frame.malformed, 1, "{cut} bytes");
    }
}

#[test]
fn a_good_packet_before_a_truncated_one_still_arrives() {
    let mut bytes = ticker(NIFTY_SPOT, 24_800.0, 1);
    bytes.extend_from_slice(&full(OPTION_ID, 100.0)[..40]);

    let frame = decode_frame(&bytes);

    assert_eq!(frame.packets.len(), 1);
    assert_eq!(frame.malformed, 1);
}

#[test]
fn an_unsupported_response_code_is_skipped_by_its_declared_length_and_named() {
    let mut bytes = header(1, 20, IDX_I, NIFTY_SPOT);
    bytes.resize(20, 0);
    bytes.extend_from_slice(&ticker(NIFTY_SPOT, 24_800.0, 1));

    let frame = decode_frame(&bytes);

    assert_eq!(
        frame.unsupported,
        vec![1],
        "an index packet has no verified layout, so it must be named rather than guessed at"
    );
    assert_eq!(
        frame.packets.len(),
        1,
        "skipping by declared length must keep the rest of the frame readable"
    );
    assert_eq!(frame.malformed, 0);
}

#[test]
fn an_unsupported_code_with_an_unusable_length_stops_the_walk_instead_of_spinning() {
    for declared in [0usize, 4, 4_096] {
        let mut bytes = header(1, declared, IDX_I, NIFTY_SPOT);
        bytes.resize(24, 0);

        let frame = decode_frame(&bytes);

        assert_eq!(frame.malformed, 1, "declared {declared}");
        assert!(frame.unsupported.is_empty(), "declared {declared}");
    }
}

#[test]
fn a_declared_length_that_disagrees_with_the_protocol_is_reported() {
    let mut bytes = ticker(NIFTY_SPOT, 24_800.0, 1);
    bytes[1..3].copy_from_slice(&8i16.to_le_bytes());

    let frame = decode_frame(&bytes);

    assert_eq!(
        frame.length_mismatch, 1,
        "framing follows the documented size, and a disagreement must surface rather than \
         silently desync the buffer"
    );
    assert_eq!(frame.packets.len(), 1);
}

#[test]
fn an_unassigned_segment_is_counted_rather_than_routed_into_a_neighbour() {
    let mut bytes = ticker(NIFTY_SPOT, 24_800.0, 1);
    bytes[3] = 6;

    let frame = decode_frame(&bytes);

    assert!(frame.packets.is_empty());
    assert_eq!(frame.unknown_segment, 1);
}

#[test]
fn an_unusable_price_reads_as_absent_and_never_as_zero() {
    for price in [0.0f32, -1.0, f32::NAN, f32::INFINITY] {
        let frame = decode_frame(&ticker(NIFTY_SPOT, price, 1));
        let Payload::Ticker {
            last_price_units, ..
        } = frame.packets[0].payload
        else {
            panic!("expected a ticker payload");
        };
        assert_eq!(
            last_price_units, None,
            "{price} is not a tradeable price and must not become a zero-cost quote"
        );
    }
}

#[test]
fn a_negative_wire_quantity_reads_as_no_quantity() {
    let mut bytes = full(OPTION_ID, 100.0);
    let depth_at = FULL_BYTES - DEPTH_LEVELS * 20;
    bytes[depth_at..depth_at + 4].copy_from_slice(&(-5i32).to_le_bytes());

    let frame = decode_frame(&bytes);
    let Payload::Full(book) = &frame.packets[0].payload else {
        panic!("expected a full payload");
    };
    let depth = book.depth;

    assert_eq!(depth[0].bid.quantity, 0);
    assert!(
        !depth[0].bid.is_available(),
        "a side with no quantity is unavailable, not free"
    );
    assert_eq!(
        frame.negative_quantity, 1,
        "zeroing the level is right, but it must be counted rather than silent"
    );
}

#[test]
fn a_last_quantity_above_the_signed_ceiling_reads_as_itself_not_as_zero() {
    let mut bytes = full(OPTION_ID, 100.0);
    bytes[12..14].copy_from_slice(&40_000u16.to_le_bytes());

    let frame = decode_frame(&bytes);
    let Payload::Full(book) = &frame.packets[0].payload else {
        panic!("expected a full payload");
    };

    assert_eq!(
        book.quote.last_quantity, 40_000,
        "lot sizes above 3,500 make a 40,000 unit trade ordinary, and reading the \
         field signed turned it into no trade at all"
    );
    assert_eq!(frame.negative_quantity, 0);
}

#[test]
fn a_supplemental_packet_carries_only_its_own_fields() {
    let frame = decode_frame(&previous_close(OPTION_ID, 97.25, 52_000));

    match &frame.packets[0].payload {
        Payload::PreviousClose {
            close_units,
            previous_open_interest,
        } => {
            assert_eq!(*close_units, units(f64::from(97.25f32)));
            assert_eq!(*previous_open_interest, 52_000);
        }
        other => panic!("expected a previous close payload, got {other:?}"),
    }
}

#[test]
fn a_broker_disconnect_reports_its_reason_code() {
    let mut bytes = header(50, DISCONNECT_BYTES, NSE_FNO, OPTION_ID);
    bytes.extend_from_slice(&805i16.to_le_bytes());

    let frame = decode_frame(&bytes);

    assert_eq!(
        frame.packets[0].payload,
        Payload::Disconnect { reason: 805 }
    );
}

#[test]
fn an_empty_frame_decodes_to_nothing_without_reporting_a_fault() {
    let frame = decode_frame(&[]);

    assert!(frame.packets.is_empty());
    assert_eq!(frame.malformed, 0);
    assert_eq!(frame.unknown_segment, 0);
}

#[test]
fn a_premium_the_wire_carries_as_f32_decodes_to_its_exact_paise() {
    let prices = [
        (351.05, 351.10),
        (351.00, 351.15),
        (350.95, 351.20),
        (350.90, 351.25),
        (350.85, 351.30),
    ];
    let frame = decode_frame(&full_with_depth(
        OPTION_ID,
        351.05,
        &depth_bytes_priced(prices),
    ));
    let Some(Payload::Full(book)) = frame.packets.first().map(|packet| packet.payload.clone())
    else {
        panic!("the Full packet decodes");
    };

    let expected: [(i64, i64); DEPTH_LEVELS] = [
        (35_105_000, 35_110_000),
        (35_100_000, 35_115_000),
        (35_095_000, 35_120_000),
        (35_090_000, 35_125_000),
        (35_085_000, 35_130_000),
    ];
    for (level, (bid, ask)) in expected.iter().enumerate() {
        assert_eq!(
            book.depth[level].bid.price_units,
            Some(*bid),
            "level {level} bid: an f32 cannot hold 351.05, so the decoder must round to paise"
        );
        assert_eq!(
            book.depth[level].ask.price_units,
            Some(*ask),
            "level {level} ask"
        );
    }
    assert_eq!(book.quote.last_price_units, Some(35_105_000));
}

#[test]
fn an_unusable_price_in_a_later_packet_does_not_erase_the_last_good_one() {
    let known = Quote {
        last_price_units: Some(35_100_000),
        average_price_units: Some(35_000_000),
        volume: 10,
        ..Quote::default()
    };
    let blank = Quote {
        last_price_units: None,
        average_price_units: None,
        volume: 12,
        ..Quote::default()
    };
    let carried = known.carried_into(blank);
    assert_eq!(carried.last_price_units, Some(35_100_000));
    assert_eq!(carried.average_price_units, Some(35_000_000));
    assert_eq!(carried.volume, 12, "everything else is the newer packet's");

    let moved = Quote {
        last_price_units: Some(35_200_000),
        ..blank
    };
    assert_eq!(known.carried_into(moved).last_price_units, Some(35_200_000));
}
