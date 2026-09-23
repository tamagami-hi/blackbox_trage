use serde::Serialize;

use crate::control::profiles::{OrderType, ProductKind, Validity};
use crate::dhan_api::instruments::segments::ExchangeSegment;
use crate::strategy::box_math::ExitReason;
use crate::strategy::depth::Side;
use crate::strategy::money::PRICE_UNITS_PER_PAISE;

pub(crate) const MAX_CORRELATION_CHARS: usize = 30;

const MAX_PRICE_PAISE: i128 = 100_000_000;
const PAISE_PER_RUPEE: f64 = 100.0;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Kind {
    Entry,
    Exit,
    Drain,
}

impl Kind {
    const fn label(self) -> &'static str {
        match self {
            Self::Entry => "an entry",
            Self::Exit => "an exit on its merits",
            Self::Drain => "a drain exit",
        }
    }

    const fn takes_a_market_order(self) -> bool {
        matches!(self, Self::Drain)
    }

    /// The kind an exit is placed as, derived from the same reason that decided its
    /// order type in `execution::plan`. The two must agree: `place` refuses a market
    /// order on `Kind::Exit`, so a drain journaled as `MARKET` and dispatched as an
    /// ordinary exit would be refused at the builder and the position would stay open.
    /// Deriving both from `ExitReason` is what stops that pairing being chosen by hand.
    pub(crate) const fn for_exit(reason: ExitReason) -> Self {
        match reason {
            ExitReason::Drain => Self::Drain,
            ExitReason::EdgeConverged | ExitReason::ProfitCapture | ExitReason::ExpirySafety => {
                Self::Exit
            }
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Envelope {
    pub(crate) segment: ExchangeSegment,
    pub(crate) product: ProductKind,
    pub(crate) order_type: OrderType,
    pub(crate) validity: Validity,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Leg {
    pub(crate) side: Side,
    pub(crate) security_id: i32,
    pub(crate) limit_units: i64,
    pub(crate) quantity_units: u32,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct Placement {
    #[serde(rename = "dhanClientId")]
    dhan_client_id: String,
    #[serde(rename = "correlationId")]
    correlation_id: String,
    #[serde(rename = "transactionType")]
    transaction_type: &'static str,
    #[serde(rename = "exchangeSegment")]
    exchange_segment: &'static str,
    #[serde(rename = "productType")]
    product_type: &'static str,
    #[serde(rename = "orderType")]
    order_type: &'static str,
    validity: &'static str,
    #[serde(rename = "securityId")]
    security_id: String,
    quantity: u32,
    price: f64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Refusal {
    Segment(ExchangeSegment),
    MarketOrder(Kind),
    CorrelationLength(usize),
    CorrelationCharacter(char),
    SecurityId(i32),
    Quantity,
    Limit(i64),
    SubPaiseLimit(i64),
}

impl Refusal {
    pub(crate) fn describe(self) -> String {
        match self {
            Self::MarketOrder(kind) => format!(
                "a market order is refused for {}: only a drain exit takes one, because there \
                 getting out matters more than the price",
                kind.label()
            ),
            Self::Segment(segment) => format!(
                "{} holds no orderable instrument, so no order can be built against it",
                segment.as_str()
            ),
            Self::CorrelationLength(chars) => format!(
                "a correlation id of {chars} characters is outside the 1 to \
                 {MAX_CORRELATION_CHARS} the broker accepts"
            ),
            Self::CorrelationCharacter(found) => format!(
                "a correlation id carries letters, digits, space, underscore and hyphen, not {found:?}"
            ),
            Self::SecurityId(id) => format!("{id} is not a security identifier the broker can use"),
            Self::Quantity => "an order for zero units is not an order".to_owned(),
            Self::Limit(units) => {
                format!("a limit of {units} price units is outside what an option premium can be")
            }
            Self::SubPaiseLimit(units) => format!(
                "a limit of {units} price units is finer than one paise, and the wire carries \
                 rupees to two decimals"
            ),
        }
    }
}

pub(crate) fn place(
    client_id: &str,
    envelope: &Envelope,
    kind: Kind,
    leg: &Leg,
    correlation: &str,
) -> Result<Placement, Refusal> {
    let exchange_segment = orderable(envelope.segment)?;
    if envelope.order_type == OrderType::Market && !kind.takes_a_market_order() {
        return Err(Refusal::MarketOrder(kind));
    }
    check_correlation(correlation)?;
    if leg.security_id <= 0 {
        return Err(Refusal::SecurityId(leg.security_id));
    }
    if leg.quantity_units == 0 {
        return Err(Refusal::Quantity);
    }
    Ok(Placement {
        dhan_client_id: client_id.to_owned(),
        correlation_id: correlation.to_owned(),
        transaction_type: transaction_type(leg.side),
        exchange_segment,
        product_type: product_type(envelope.product),
        order_type: order_type(envelope.order_type),
        validity: validity(envelope.validity),
        security_id: leg.security_id.to_string(),
        quantity: leg.quantity_units,
        price: rupees(leg.limit_units)?,
    })
}

pub(crate) fn check_correlation(correlation: &str) -> Result<(), Refusal> {
    let chars = correlation.chars().count();
    if chars == 0 || chars > MAX_CORRELATION_CHARS {
        return Err(Refusal::CorrelationLength(chars));
    }
    match correlation
        .chars()
        .find(|found| !(found.is_ascii_alphanumeric() || matches!(found, ' ' | '_' | '-')))
    {
        Some(found) => Err(Refusal::CorrelationCharacter(found)),
        None => Ok(()),
    }
}

const fn orderable(segment: ExchangeSegment) -> Result<&'static str, Refusal> {
    match segment {
        ExchangeSegment::IdxI => Err(Refusal::Segment(segment)),
        tradable => Ok(tradable.as_str()),
    }
}

fn rupees(limit_units: i64) -> Result<f64, Refusal> {
    if limit_units <= 0 {
        return Err(Refusal::Limit(limit_units));
    }
    let units = i128::from(limit_units);
    if units % PRICE_UNITS_PER_PAISE != 0 {
        return Err(Refusal::SubPaiseLimit(limit_units));
    }
    let paise = units / PRICE_UNITS_PER_PAISE;
    if paise > MAX_PRICE_PAISE {
        return Err(Refusal::Limit(limit_units));
    }
    Ok(paise as f64 / PAISE_PER_RUPEE)
}

const fn transaction_type(side: Side) -> &'static str {
    match side {
        Side::Buy => "BUY",
        Side::Sell => "SELL",
    }
}

const fn product_type(product: ProductKind) -> &'static str {
    match product {
        ProductKind::Margin => "MARGIN",
        ProductKind::Intraday => "INTRADAY",
    }
}

const fn order_type(order_type: OrderType) -> &'static str {
    match order_type {
        OrderType::Limit => "LIMIT",
        OrderType::Market => "MARKET",
    }
}

const fn validity(validity: Validity) -> &'static str {
    match validity {
        Validity::Day => "DAY",
        Validity::Ioc => "IOC",
    }
}

#[cfg(test)]
#[path = "../../../tests/dhan_api/orders/request.rs"]
mod tests;
