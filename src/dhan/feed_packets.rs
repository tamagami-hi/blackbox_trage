use super::instruments::master::to_quoted_price_units;
use super::instruments::segments::ExchangeSegment;

pub(crate) const HEADER_BYTES: usize = 8;
pub(crate) const DEPTH_LEVELS: usize = 5;

const TICKER_BYTES: usize = 16;
const QUOTE_BYTES: usize = 50;
const OPEN_INTEREST_BYTES: usize = 12;
const PREVIOUS_CLOSE_BYTES: usize = 16;
const FULL_BYTES: usize = 162;
const DISCONNECT_BYTES: usize = 10;

const CODE_TICKER: u8 = 2;
const CODE_QUOTE: u8 = 4;
const CODE_OPEN_INTEREST: u8 = 5;
const CODE_PREVIOUS_CLOSE: u8 = 6;
const CODE_FULL: u8 = 8;
const CODE_DISCONNECT: u8 = 50;

const fn documented_length(code: u8) -> Option<usize> {
    match code {
        CODE_TICKER => Some(TICKER_BYTES),
        CODE_QUOTE => Some(QUOTE_BYTES),
        CODE_OPEN_INTEREST => Some(OPEN_INTEREST_BYTES),
        CODE_PREVIOUS_CLOSE => Some(PREVIOUS_CLOSE_BYTES),
        CODE_FULL => Some(FULL_BYTES),
        CODE_DISCONNECT => Some(DISCONNECT_BYTES),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Day {
    pub(crate) open_units: Option<i64>,
    pub(crate) close_units: Option<i64>,
    pub(crate) high_units: Option<i64>,
    pub(crate) low_units: Option<i64>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Quote {
    pub(crate) last_price_units: Option<i64>,
    pub(crate) last_quantity: u32,
    pub(crate) last_trade_at: i32,
    pub(crate) average_price_units: Option<i64>,
    pub(crate) volume: u32,
    pub(crate) total_sell_quantity: u32,
    pub(crate) total_buy_quantity: u32,
    pub(crate) day: Day,
}

impl Quote {
    pub(crate) fn carried_into(self, next: Self) -> Self {
        Self {
            last_price_units: next.last_price_units.or(self.last_price_units),
            average_price_units: next.average_price_units.or(self.average_price_units),
            ..next
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct OpenInterest {
    pub(crate) current: u32,
    pub(crate) day_high: u32,
    pub(crate) day_low: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct DepthSide {
    pub(crate) price_units: Option<i64>,
    pub(crate) quantity: u32,
    pub(crate) orders: u16,
}

impl DepthSide {
    pub(crate) fn is_available(&self) -> bool {
        self.price_units.is_some() && self.quantity > 0
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct DepthLevel {
    pub(crate) bid: DepthSide,
    pub(crate) ask: DepthSide,
}

pub(crate) type Depth = [DepthLevel; DEPTH_LEVELS];
pub(crate) type Ladder = [DepthSide; DEPTH_LEVELS];

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Book {
    pub(crate) quote: Quote,
    pub(crate) open_interest: OpenInterest,
    pub(crate) depth: Depth,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Payload {
    Ticker {
        last_price_units: Option<i64>,
        last_trade_at: i32,
    },
    Quote(Quote),
    Full(Box<Book>),
    OpenInterest(u32),
    PreviousClose {
        close_units: Option<i64>,
        previous_open_interest: u32,
    },
    Disconnect {
        reason: i16,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Packet {
    pub(crate) segment: ExchangeSegment,
    pub(crate) security_id: i32,
    pub(crate) payload: Payload,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Frame {
    pub(crate) packets: Vec<Packet>,
    pub(crate) unsupported: Vec<u8>,
    pub(crate) unknown_segment: u64,
    pub(crate) malformed: u64,
    pub(crate) length_mismatch: u64,
    pub(crate) depth_unordered: u64,
    pub(crate) negative_quantity: u64,
}

struct Reader<'frame> {
    bytes: &'frame [u8],
    at: usize,
    negative_quantity: u64,
}

impl<'frame> Reader<'frame> {
    const fn new(bytes: &'frame [u8]) -> Self {
        Self {
            bytes,
            at: 0,
            negative_quantity: 0,
        }
    }

    fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
        let end = self.at.checked_add(N)?;
        let slice = self.bytes.get(self.at..end)?;
        let taken = <[u8; N]>::try_from(slice).ok()?;
        self.at = end;
        Some(taken)
    }

    fn u8(&mut self) -> Option<u8> {
        self.take::<1>().map(|bytes| bytes[0])
    }

    fn i16(&mut self) -> Option<i16> {
        self.take::<2>().map(i16::from_le_bytes)
    }

    fn i32(&mut self) -> Option<i32> {
        self.take::<4>().map(i32::from_le_bytes)
    }

    fn f32(&mut self) -> Option<f32> {
        self.take::<4>().map(f32::from_le_bytes)
    }

    fn price_units(&mut self) -> Option<Option<i64>> {
        self.f32()
            .map(|price| to_quoted_price_units(f64::from(price)))
    }

    fn quantity32(&mut self) -> Option<u32> {
        let value = self.i32()?;
        match u32::try_from(value) {
            Ok(quantity) => Some(quantity),
            Err(_) => {
                self.negative_quantity += 1;
                Some(0)
            }
        }
    }

    fn quantity16(&mut self) -> Option<u16> {
        self.take::<2>().map(u16::from_le_bytes)
    }
}

pub(crate) fn decode_frame(bytes: &[u8]) -> Frame {
    let mut frame = Frame::default();
    let mut at = 0;

    while at < bytes.len() {
        let rest = &bytes[at..];
        if rest.len() < HEADER_BYTES {
            frame.malformed += 1;
            break;
        }

        let mut reader = Reader::new(rest);
        let (Some(code), Some(declared), Some(segment_code), Some(security_id)) =
            (reader.u8(), reader.i16(), reader.u8(), reader.i32())
        else {
            frame.malformed += 1;
            break;
        };
        let declared = usize::try_from(declared).unwrap_or(0);

        let Some(length) = documented_length(code) else {
            if declared < HEADER_BYTES || declared > rest.len() {
                frame.malformed += 1;
                break;
            }
            frame.unsupported.push(code);
            at += declared;
            continue;
        };
        if declared != length {
            frame.length_mismatch += 1;
        }
        if rest.len() < length {
            frame.malformed += 1;
            break;
        }

        let decoded = payload(code, &mut reader);
        frame.negative_quantity += reader.negative_quantity;

        match (ExchangeSegment::from_code(segment_code), decoded) {
            (Some(segment), Some(payload)) => match &payload {
                Payload::Full(book) if !depth_is_ordered(&book.depth) => {
                    frame.depth_unordered += 1;
                }
                _ => frame.packets.push(Packet {
                    segment,
                    security_id,
                    payload,
                }),
            },
            (None, _) => frame.unknown_segment += 1,
            (_, None) => frame.malformed += 1,
        }
        at += length;
    }

    frame
}

fn payload(code: u8, reader: &mut Reader) -> Option<Payload> {
    match code {
        CODE_TICKER => Some(Payload::Ticker {
            last_price_units: reader.price_units()?,
            last_trade_at: reader.i32()?,
        }),
        CODE_QUOTE => {
            let mut quote = quote_head(reader)?;
            quote.day = day(reader)?;
            Some(Payload::Quote(quote))
        }
        CODE_OPEN_INTEREST => Some(Payload::OpenInterest(reader.quantity32()?)),
        CODE_PREVIOUS_CLOSE => Some(Payload::PreviousClose {
            close_units: reader.price_units()?,
            previous_open_interest: reader.quantity32()?,
        }),
        CODE_FULL => {
            let mut quote = quote_head(reader)?;
            let open_interest = OpenInterest {
                current: reader.quantity32()?,
                day_high: reader.quantity32()?,
                day_low: reader.quantity32()?,
            };
            quote.day = day(reader)?;
            let mut depth = Depth::default();
            for level in &mut depth {
                *level = depth_level(reader)?;
            }
            Some(Payload::Full(Box::new(Book {
                quote,
                open_interest,
                depth,
            })))
        }
        CODE_DISCONNECT => Some(Payload::Disconnect {
            reason: reader.i16()?,
        }),
        _ => None,
    }
}

fn quote_head(reader: &mut Reader) -> Option<Quote> {
    Some(Quote {
        last_price_units: reader.price_units()?,
        last_quantity: u32::from(reader.quantity16()?),
        last_trade_at: reader.i32()?,
        average_price_units: reader.price_units()?,
        volume: reader.quantity32()?,
        total_sell_quantity: reader.quantity32()?,
        total_buy_quantity: reader.quantity32()?,
        day: Day::default(),
    })
}

fn day(reader: &mut Reader) -> Option<Day> {
    Some(Day {
        open_units: reader.price_units()?,
        close_units: reader.price_units()?,
        high_units: reader.price_units()?,
        low_units: reader.price_units()?,
    })
}

fn depth_level(reader: &mut Reader) -> Option<DepthLevel> {
    let bid_quantity = reader.quantity32()?;
    let ask_quantity = reader.quantity32()?;
    let bid_orders = reader.quantity16()?;
    let ask_orders = reader.quantity16()?;
    let bid_price_units = reader.price_units()?;
    let ask_price_units = reader.price_units()?;

    Some(DepthLevel {
        bid: DepthSide {
            price_units: bid_price_units,
            quantity: bid_quantity,
            orders: bid_orders,
        },
        ask: DepthSide {
            price_units: ask_price_units,
            quantity: ask_quantity,
            orders: ask_orders,
        },
    })
}

fn depth_is_ordered(depth: &Depth) -> bool {
    let mut previous_bid = i64::MAX;
    let mut previous_ask = i64::MIN;

    for level in depth {
        let bid = level.bid.price_units.unwrap_or(previous_bid);
        let ask = level.ask.price_units.unwrap_or(previous_ask);
        if bid > previous_bid || ask < previous_ask {
            return false;
        }
        previous_bid = bid;
        previous_ask = ask;
    }

    true
}

#[cfg(test)]
#[path = "../../tests/dhan/feed_packets.rs"]
mod tests;
