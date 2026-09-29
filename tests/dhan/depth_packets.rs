use super::*;

const OPTION_ID: i32 = 65_461;
const NSE_FNO: u8 = 2;

fn header(length: usize, code: u8, segment: u8, security_id: i32) -> Vec<u8> {
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&(length as i16).to_le_bytes());
    bytes.push(code);
    bytes.push(segment);
    bytes.extend_from_slice(&security_id.to_le_bytes());
    bytes.extend_from_slice(&7u32.to_le_bytes());
    bytes
}

fn book(code: u8, security_id: i32, prices: &[f64]) -> Vec<u8> {
    let mut bytes = header(BOOK_BYTES, code, NSE_FNO, security_id);
    for level in 0..DEEP_LEVELS {
        let (price, quantity, orders) = match prices.get(level) {
            Some(price) => (*price, 75u32 * (level as u32 + 1), level as u32 + 1),
            None => (0.0, 0, 0),
        };
        bytes.extend_from_slice(&price.to_le_bytes());
        bytes.extend_from_slice(&quantity.to_le_bytes());
        bytes.extend_from_slice(&orders.to_le_bytes());
    }
    bytes
}

fn descending(from: f64, count: usize) -> Vec<f64> {
    (0..count).map(|at| from - 0.05 * at as f64).collect()
}

fn ascending(from: f64, count: usize) -> Vec<f64> {
    (0..count).map(|at| from + 0.05 * at as f64).collect()
}

fn units(price: f64) -> Option<i64> {
    to_quoted_price_units(price)
}

#[test]
fn a_bid_packet_decodes_twenty_levels_best_first() {
    let frame = decode_deep_frame(&book(CODE_BID, OPTION_ID, &descending(101.0, 20)));

    assert_eq!(frame.packets.len(), 1, "{frame:?}");
    let packet = &frame.packets[0];
    assert_eq!(packet.segment, ExchangeSegment::NseFno);
    assert_eq!(packet.security_id, OPTION_ID);
    assert_eq!(packet.side, DeepSide::Bid);
    assert_eq!(packet.levels[0].price_units, units(101.0));
    assert_eq!(packet.levels[0].quantity, 75);
    assert_eq!(packet.levels[19].price_units, units(100.05));
    assert_eq!(packet.levels[19].quantity, 1_500);
    assert_eq!(packet.levels[19].orders, 20);
}

#[test]
fn bid_and_ask_packets_stacked_in_one_message_are_both_read() {
    let mut bytes = book(CODE_BID, OPTION_ID, &descending(101.0, 20));
    bytes.extend(book(CODE_ASK, OPTION_ID, &ascending(101.5, 20)));

    let frame = decode_deep_frame(&bytes);

    assert_eq!(frame.packets.len(), 2);
    assert_eq!(frame.packets[0].side, DeepSide::Bid);
    assert_eq!(frame.packets[1].side, DeepSide::Ask);
    assert_eq!(frame.packets[1].levels[0].price_units, units(101.5));
    assert_eq!(frame.malformed, 0);
}

#[test]
fn an_empty_level_is_unavailable_not_a_zero_price_quote() {
    let frame = decode_deep_frame(&book(CODE_ASK, OPTION_ID, &ascending(3.0, 4)));

    let levels = frame.packets[0].levels;
    assert!(levels[3].is_available());
    assert!(
        !levels[4].is_available(),
        "a level Dhan left at zero must not read as a price of zero"
    );
    assert_eq!(levels[4].price_units, None);
}

#[test]
fn a_book_out_of_price_order_is_dropped_and_counted() {
    let crossed = [101.0, 101.5, 100.0];
    let frame = decode_deep_frame(&book(CODE_BID, OPTION_ID, &crossed));

    assert!(frame.packets.is_empty());
    assert_eq!(frame.unordered, 1);
}

#[test]
fn a_disconnect_packet_carries_its_reason() {
    let mut bytes = header(DISCONNECT_BYTES, CODE_DISCONNECT, NSE_FNO, 0);
    bytes.extend_from_slice(&805i16.to_le_bytes());

    let frame = decode_deep_frame(&bytes);

    assert_eq!(frame.disconnect, Some(805));
    assert!(frame.packets.is_empty());
}

#[test]
fn a_truncated_book_is_malformed_not_read_past_its_end() {
    let mut bytes = book(CODE_BID, OPTION_ID, &descending(101.0, 20));
    bytes.truncate(BOOK_BYTES - 1);

    let frame = decode_deep_frame(&bytes);

    assert!(frame.packets.is_empty());
    assert_eq!(frame.malformed, 1);
}

#[test]
fn an_unknown_segment_is_counted_and_the_next_packet_still_read() {
    let mut bytes = book(CODE_BID, OPTION_ID, &descending(101.0, 20));
    bytes[3] = 99;
    bytes.extend(book(CODE_ASK, OPTION_ID, &ascending(101.5, 20)));

    let frame = decode_deep_frame(&bytes);

    assert_eq!(frame.unknown_segment, 1);
    assert_eq!(frame.packets.len(), 1);
    assert_eq!(frame.packets[0].side, DeepSide::Ask);
}

#[test]
fn a_declared_length_that_disagrees_is_counted_and_the_documented_size_is_used() {
    let mut bytes = book(CODE_BID, OPTION_ID, &descending(101.0, 20));
    bytes[0..2].copy_from_slice(&320i16.to_le_bytes());
    bytes.extend(book(CODE_ASK, OPTION_ID, &ascending(101.5, 20)));

    let frame = decode_deep_frame(&bytes);

    assert_eq!(frame.length_mismatch, 1);
    assert_eq!(frame.packets.len(), 2);
}

#[test]
fn subscribing_names_request_code_23_and_every_instrument() {
    let batch = [
        Subscription {
            segment: ExchangeSegment::NseFno,
            security_id: "65461".to_owned(),
        },
        Subscription {
            segment: ExchangeSegment::NseFno,
            security_id: "65462".to_owned(),
        },
    ];

    let request: serde_json::Value =
        serde_json::from_str(&subscribe_request(&batch)).expect("the request is JSON");

    assert_eq!(request["RequestCode"], 23);
    assert_eq!(request["InstrumentCount"], 2);
    assert_eq!(request["InstrumentList"][1]["ExchangeSegment"], "NSE_FNO");
    assert_eq!(request["InstrumentList"][1]["SecurityId"], "65462");
    let unsubscribe: serde_json::Value =
        serde_json::from_str(&unsubscribe_request(&batch)).expect("the request is JSON");
    assert_eq!(unsubscribe["RequestCode"], 24);
}

#[test]
fn the_url_carries_the_client_token_and_auth_type() {
    let url = depth_url("1000000003", "a-token");

    assert!(url.starts_with("wss://depth-api-feed.dhan.co/twentydepth?"));
    assert!(url.contains("token=a-token"));
    assert!(url.contains("clientId=1000000003"));
    assert!(url.contains("authType=2"));
}
