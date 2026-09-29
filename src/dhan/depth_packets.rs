use serde_json::json;

use super::feed_packets::DepthSide;
use super::instruments::master::to_quoted_price_units;
use super::instruments::segments::ExchangeSegment;
use super::instruments::subscription::Subscription;

pub(crate) const DEEP_LEVELS: usize = 20;
pub(crate) const DEEP_PER_CONNECTION: usize = 50;
pub(crate) const DEPTH_FEED_URL: &str = "wss://depth-api-feed.dhan.co/twentydepth";

const HEADER_BYTES: usize = 12;
const LEVEL_BYTES: usize = 16;
const BOOK_BYTES: usize = HEADER_BYTES + DEEP_LEVELS * LEVEL_BYTES;
const DISCONNECT_BYTES: usize = HEADER_BYTES + 2;

const CODE_BID: u8 = 41;
const CODE_DISCONNECT: u8 = 50;
const CODE_ASK: u8 = 51;

const REQUEST_SUBSCRIBE: u16 = 23;
const REQUEST_UNSUBSCRIBE: u16 = 24;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) enum DeepSide {
    Bid,
    Ask,
}

pub(crate) type DeepLevels = [DepthSide; DEEP_LEVELS];

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct DeepPacket {
    pub(crate) segment: ExchangeSegment,
    pub(crate) security_id: i32,
    pub(crate) side: DeepSide,
    pub(crate) levels: DeepLevels,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct DeepFrame {
    pub(crate) packets: Vec<DeepPacket>,
    pub(crate) disconnect: Option<i16>,
    pub(crate) malformed: u64,
    pub(crate) length_mismatch: u64,
    pub(crate) unknown_segment: u64,
    pub(crate) unordered: u64,
    pub(crate) unsupported: u64,
}

struct Header {
    declared: usize,
    code: u8,
    segment_code: u8,
    security_id: i32,
}

fn header_of(bytes: &[u8]) -> Option<Header> {
    let declared = i16::from_le_bytes(bytes.get(0..2)?.try_into().ok()?);
    Some(Header {
        declared: usize::try_from(declared).unwrap_or(0),
        code: *bytes.get(2)?,
        segment_code: *bytes.get(3)?,
        security_id: i32::from_le_bytes(bytes.get(4..8)?.try_into().ok()?),
    })
}

fn level_of(bytes: &[u8]) -> Option<DepthSide> {
    let price = f64::from_le_bytes(bytes.get(0..8)?.try_into().ok()?);
    let quantity = u32::from_le_bytes(bytes.get(8..12)?.try_into().ok()?);
    let orders = u32::from_le_bytes(bytes.get(12..16)?.try_into().ok()?);
    if quantity == 0 || price <= 0.0 {
        return Some(DepthSide::default());
    }
    Some(DepthSide {
        price_units: to_quoted_price_units(price),
        quantity,
        orders: u16::try_from(orders).unwrap_or(u16::MAX),
    })
}

fn levels_of(bytes: &[u8]) -> Option<DeepLevels> {
    let mut levels = [DepthSide::default(); DEEP_LEVELS];
    for (at, level) in levels.iter_mut().enumerate() {
        let start = HEADER_BYTES + at * LEVEL_BYTES;
        *level = level_of(bytes.get(start..start + LEVEL_BYTES)?)?;
    }
    Some(levels)
}

pub(crate) fn is_ordered(levels: &DeepLevels, side: DeepSide) -> bool {
    let prices: Vec<i64> = levels
        .iter()
        .filter(|level| level.is_available())
        .filter_map(|level| level.price_units)
        .collect();
    prices.windows(2).all(|pair| match side {
        DeepSide::Bid => pair[0] > pair[1],
        DeepSide::Ask => pair[0] < pair[1],
    })
}

pub(crate) fn decode_deep_frame(bytes: &[u8]) -> DeepFrame {
    let mut frame = DeepFrame::default();
    let mut at = 0;
    while at < bytes.len() {
        let rest = &bytes[at..];
        let Some(header) = header_of(rest).filter(|_| rest.len() >= HEADER_BYTES) else {
            frame.malformed += 1;
            break;
        };
        let side = match header.code {
            CODE_BID => Some(DeepSide::Bid),
            CODE_ASK => Some(DeepSide::Ask),
            _ => None,
        };
        let documented = match header.code {
            CODE_BID | CODE_ASK => Some(BOOK_BYTES),
            CODE_DISCONNECT => Some(DISCONNECT_BYTES),
            _ => None,
        };
        let Some(length) = documented else {
            if header.declared < HEADER_BYTES || header.declared > rest.len() {
                frame.malformed += 1;
                break;
            }
            frame.unsupported += 1;
            at += header.declared;
            continue;
        };
        if rest.len() < length {
            frame.malformed += 1;
            break;
        }
        if header.declared != length {
            frame.length_mismatch += 1;
        }
        at += length;

        let Some(side) = side else {
            frame.disconnect = rest
                .get(HEADER_BYTES..DISCONNECT_BYTES)
                .and_then(|reason| reason.try_into().ok())
                .map(i16::from_le_bytes);
            continue;
        };
        let Some(segment) = ExchangeSegment::from_code(header.segment_code) else {
            frame.unknown_segment += 1;
            continue;
        };
        let Some(levels) = levels_of(rest) else {
            frame.malformed += 1;
            continue;
        };
        if !is_ordered(&levels, side) {
            frame.unordered += 1;
            continue;
        }
        frame.packets.push(DeepPacket {
            segment,
            security_id: header.security_id,
            side,
            levels,
        });
    }
    frame
}

pub(crate) fn depth_url(client_id: &str, access_token: &str) -> String {
    format!("{DEPTH_FEED_URL}?token={access_token}&clientId={client_id}&authType=2")
}

pub(crate) fn subscribe_request(batch: &[Subscription]) -> String {
    request(REQUEST_SUBSCRIBE, batch)
}

pub(crate) fn unsubscribe_request(batch: &[Subscription]) -> String {
    request(REQUEST_UNSUBSCRIBE, batch)
}

fn request(code: u16, batch: &[Subscription]) -> String {
    json!({
        "RequestCode": code,
        "InstrumentCount": batch.len(),
        "InstrumentList": batch
            .iter()
            .map(|instrument| json!({
                "ExchangeSegment": instrument.segment.as_str(),
                "SecurityId": instrument.security_id,
            }))
            .collect::<Vec<_>>(),
    })
    .to_string()
}

#[cfg(test)]
#[path = "../../tests/dhan/depth_packets.rs"]
mod tests;
