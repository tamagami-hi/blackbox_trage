use std::time::Duration;

use reqwest::Client;
use serde_json::Value;

use super::reply::{Stated, clip, error_text};
use super::updates::{OrderUpdate, Source, count_of, present, price_units, units};
use crate::dhan_api::dhan_rest_polls::API_BASE;
use crate::dhan_api::pacing::{Bucket, Pacer, Priority};

const HTTP_TIMEOUT_SECONDS: u64 = 10;
const MAX_RESPONSE_BYTES: usize = 2 * 1024 * 1024;

const ORDER_ID_KEYS: [&str; 2] = ["orderId", "order_id"];
const CORRELATION_KEYS: [&str; 2] = ["correlationId", "correlation_id"];
const STATUS_KEYS: [&str; 2] = ["orderStatus", "order_status"];
const QUANTITY_KEYS: [&str; 2] = ["quantity", "orderQuantity"];
const FILLED_KEYS: [&str; 3] = ["filledQty", "filled_qty", "filledQuantity"];
const REMAINING_KEYS: [&str; 2] = ["remainingQuantity", "remaining_quantity"];
const AVERAGE_KEYS: [&str; 2] = ["averageTradedPrice", "average_traded_price"];
const OMS_CODE_KEYS: [&str; 2] = ["omsErrorCode", "oms_error_code"];
const OMS_DETAIL_KEYS: [&str; 2] = ["omsErrorDescription", "oms_error_description"];
const TRADE_ID_KEYS: [&str; 2] = ["exchangeTradeId", "exchange_trade_id"];
const EXCHANGE_ORDER_KEYS: [&str; 2] = ["exchangeOrderId", "exchange_order_id"];
const TRADED_QUANTITY_KEYS: [&str; 2] = ["tradedQuantity", "traded_quantity"];
const TRADED_PRICE_KEYS: [&str; 2] = ["tradedPrice", "traded_price"];
const TRADE_TIME_KEYS: [&str; 2] = ["exchangeTime", "exchange_time"];

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct OrderState {
    pub(crate) order_id: String,
    pub(crate) correlation: Option<String>,
    pub(crate) stated: Stated,
    pub(crate) requested_units: Option<u32>,
    pub(crate) filled_units: Option<u32>,
    pub(crate) remaining_units: Option<u32>,
    pub(crate) average_price_units: Option<i64>,
    pub(crate) oms_code: Option<String>,
    pub(crate) oms_detail: Option<String>,
}

impl OrderState {
    pub(crate) fn update(&self) -> OrderUpdate {
        OrderUpdate {
            source: Source::Read,
            order_id: self.order_id.clone(),
            correlation: self.correlation.clone(),
            stated: self.stated.clone(),
            quantity_units: self.requested_units,
            filled_units: self.filled_units,
            average_price_units: self.average_price_units,
            reason_code: self.oms_code.clone(),
            reason: self.oms_detail.clone(),
        }
    }

    pub(crate) fn refusal(&self) -> Option<String> {
        let named: Vec<&str> = [self.oms_code.as_deref(), self.oms_detail.as_deref()]
            .into_iter()
            .flatten()
            .collect();
        (!named.is_empty()).then(|| clip(&named.join(", ")))
    }

    pub(crate) fn describe(&self) -> String {
        let quantities = format!(
            "{} requested, {} filled, {} remaining",
            units(self.requested_units),
            units(self.filled_units),
            units(self.remaining_units)
        );
        let mut line = format!(
            "order {} {} {}, {quantities}",
            self.order_id,
            self.correlation.as_deref().map_or_else(
                || "with no correlation id".to_owned(),
                |tag| format!("as {tag}")
            ),
            self.stated.describe()
        );
        if let Some(price) = self.average_price_units {
            line.push_str(&format!(", an average traded price of {price} price units"));
        }
        if let Some(refusal) = self.refusal() {
            line.push_str(&format!(", refused: {refusal}"));
        }
        line
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct TradeRow {
    pub(crate) order_id: Option<String>,
    pub(crate) exchange_order_id: Option<String>,
    pub(crate) trade_id: Option<String>,
    pub(crate) quantity_units: Option<u32>,
    pub(crate) price_text: Option<String>,
    pub(crate) at_text: Option<String>,
}

impl TradeRow {
    pub(crate) fn describe(&self) -> String {
        format!(
            "trade {} on order {} exchange order {}, {} units at {} on {}",
            optional(self.trade_id.as_deref()),
            optional(self.order_id.as_deref()),
            optional(self.exchange_order_id.as_deref()),
            units(self.quantity_units),
            optional(self.price_text.as_deref()),
            optional(self.at_text.as_deref())
        )
    }

    pub(crate) fn identifies_itself(&self) -> bool {
        match (&self.trade_id, &self.order_id, &self.exchange_order_id) {
            (Some(trade), order, exchange) => {
                Some(trade) != order.as_ref() && Some(trade) != exchange.as_ref()
            }
            (None, _, _) => false,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Found {
    Order(Box<OrderState>),
    Absent,
    Unknown(String),
}

impl Found {
    pub(crate) fn describe(&self) -> String {
        match self {
            Self::Order(state) => state.describe(),
            Self::Absent => {
                "absent from the whole day's book, which is the only evidence an order was \
                 never taken"
                    .to_owned()
            }
            Self::Unknown(detail) => format!("unknown, so nothing may be concluded: {detail}"),
        }
    }
}

pub(crate) fn read_order(http_status: u16, body: &str) -> Found {
    let Some(parsed) = decode(http_status, body) else {
        return Found::Unknown(unreadable(http_status, body));
    };
    let row = match &parsed {
        Value::Array(rows) if rows.len() == 1 => &rows[0],
        Value::Array(rows) => {
            return Found::Unknown(format!(
                "HTTP {http_status} answered with {} rows where one order was asked for",
                rows.len()
            ));
        }
        found => found,
    };
    match state_of(row) {
        Some(state) => Found::Order(Box::new(state)),
        None => Found::Unknown(format!("HTTP {http_status} named no order: {}", clip(body))),
    }
}

pub(crate) fn read_book(http_status: u16, body: &str) -> Result<Vec<OrderState>, String> {
    let Some(parsed) = decode(http_status, body) else {
        return Err(unreadable(http_status, body));
    };
    let Value::Array(rows) = parsed else {
        return Err(format!(
            "HTTP {http_status} answered with something other than a list of orders: {}",
            clip(body)
        ));
    };
    Ok(rows.iter().filter_map(state_of).collect())
}

pub(crate) fn read_trades(http_status: u16, body: &str) -> Result<Vec<TradeRow>, String> {
    let Some(parsed) = decode(http_status, body) else {
        return Err(unreadable(http_status, body));
    };
    let rows = match parsed {
        Value::Array(rows) => rows,
        found => vec![found],
    };
    Ok(rows.iter().map(trade_of).collect())
}

pub(crate) fn locate(book: &[OrderState], correlation: &str) -> Found {
    match book
        .iter()
        .find(|state| state.correlation.as_deref() == Some(correlation))
    {
        Some(state) => Found::Order(Box::new(state.clone())),
        None => Found::Absent,
    }
}

fn decode(http_status: u16, body: &str) -> Option<Value> {
    if body.trim().is_empty() || !(200..300).contains(&http_status) {
        return None;
    }
    serde_json::from_str::<Value>(body).ok()
}

fn unreadable(http_status: u16, body: &str) -> String {
    match serde_json::from_str::<Value>(body)
        .ok()
        .as_ref()
        .and_then(error_text)
    {
        Some(detail) => format!("HTTP {http_status}: {detail}"),
        None if body.trim().is_empty() => format!("HTTP {http_status} carried no body"),
        None => format!("HTTP {http_status}: {}", clip(body)),
    }
}

fn state_of(row: &Value) -> Option<OrderState> {
    Some(OrderState {
        order_id: present(row, &ORDER_ID_KEYS)?,
        correlation: present(row, &CORRELATION_KEYS),
        stated: Stated::of(present(row, &STATUS_KEYS)),
        requested_units: count_of(row, &QUANTITY_KEYS),
        filled_units: count_of(row, &FILLED_KEYS),
        remaining_units: count_of(row, &REMAINING_KEYS),
        average_price_units: present(row, &AVERAGE_KEYS).and_then(|text| price_units(&text)),
        oms_code: present(row, &OMS_CODE_KEYS),
        oms_detail: present(row, &OMS_DETAIL_KEYS),
    })
}

fn trade_of(row: &Value) -> TradeRow {
    TradeRow {
        order_id: present(row, &ORDER_ID_KEYS),
        exchange_order_id: present(row, &EXCHANGE_ORDER_KEYS),
        trade_id: present(row, &TRADE_ID_KEYS),
        quantity_units: count_of(row, &TRADED_QUANTITY_KEYS),
        price_text: present(row, &TRADED_PRICE_KEYS),
        at_text: present(row, &TRADE_TIME_KEYS),
    }
}

fn optional(found: Option<&str>) -> String {
    found.map_or_else(|| "unstated".to_owned(), ToOwned::to_owned)
}

pub(crate) struct Reader {
    client: Client,
    client_id: String,
    access_token: String,
    base: String,
}

impl Reader {
    pub(crate) fn new(client_id: &str, access_token: &str, base: &str) -> Result<Self, String> {
        Ok(Self {
            client: Client::builder()
                .timeout(Duration::from_secs(HTTP_TIMEOUT_SECONDS))
                .build()
                .map_err(|_| "the order reader's client could not be built".to_owned())?,
            client_id: client_id.to_owned(),
            access_token: access_token.to_owned(),
            base: base.to_owned(),
        })
    }

    pub(crate) fn live(client_id: &str, access_token: &str) -> Result<Self, String> {
        Self::new(client_id, access_token, API_BASE)
    }

    pub(crate) async fn by_order_id(&self, order_id: &str, pacer: &Pacer) -> Found {
        match self.fetch(&format!("/orders/{order_id}"), pacer).await {
            Ok((status, body)) => read_order(status, &body),
            Err(detail) => Found::Unknown(detail),
        }
    }

    pub(crate) async fn by_correlation(&self, correlation: &str, pacer: &Pacer) -> Found {
        match self
            .fetch(&format!("/orders/external/{correlation}"), pacer)
            .await
        {
            Ok((status, body)) => read_order(status, &body),
            Err(detail) => Found::Unknown(detail),
        }
    }

    pub(crate) async fn trades_of(
        &self,
        order_id: &str,
        pacer: &Pacer,
    ) -> Result<Vec<TradeRow>, String> {
        let (status, body) = self.fetch(&format!("/trades/{order_id}"), pacer).await?;
        read_trades(status, &body)
    }

    pub(crate) async fn fetch(&self, path: &str, pacer: &Pacer) -> Result<(u16, String), String> {
        if !pacer.permit(Bucket::Order, Priority::Critical).await {
            return Err("the rate pacer is gone, so no order read may be made".to_owned());
        }
        crate::dhan_api::usage::note_order_poll();
        let response = self
            .client
            .get(format!("{}{path}", self.base))
            .header("Accept", "application/json")
            .header("access-token", &self.access_token)
            .header("client-id", &self.client_id)
            .send()
            .await
            .map_err(|error| format!("the read of {path} failed: {error}"))?;
        let status = response.status().as_u16();
        let bytes = response
            .bytes()
            .await
            .map_err(|error| format!("the read of {path} could not be received: {error}"))?;
        if bytes.len() > MAX_RESPONSE_BYTES {
            return Err(format!(
                "the read of {path} answered {} bytes, past the {MAX_RESPONSE_BYTES} limit",
                bytes.len()
            ));
        }
        Ok((status, String::from_utf8_lossy(&bytes).into_owned()))
    }
}

#[cfg(test)]
#[path = "../../../tests/dhan_api/orders/reads.rs"]
mod tests;
