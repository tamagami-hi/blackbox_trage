use std::time::Duration;

use reqwest::{Client, Method};
use serde_json::Value;

use super::reply::{Outcome, Stated, Status, clip, error_text, read_placement};
use super::request::Placement;
use super::updates::present;
use crate::dhan_api::dhan_rest_polls::API_BASE;
use crate::dhan_api::pacing::{Bucket, Pacer, Priority};

const HTTP_TIMEOUT_SECONDS: u64 = 10;
const MAX_RESPONSE_BYTES: usize = 64 * 1024;
const ORDER_ID_KEYS: [&str; 2] = ["orderId", "order_id"];
const STATUS_KEYS: [&str; 2] = ["orderStatus", "order_status"];

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Withdrawal {
    Cancelled { order_id: String },
    Refused(String),
    Unknown(String),
}

#[derive(Clone, Debug)]
pub(crate) struct OrderDesk {
    client: Client,
    client_id: String,
    access_token: String,
    base: String,
}

impl OrderDesk {
    pub(crate) fn new(client_id: &str, access_token: &str, base: &str) -> Result<Self, String> {
        Ok(Self {
            client: Client::builder()
                .timeout(Duration::from_secs(HTTP_TIMEOUT_SECONDS))
                .build()
                .map_err(|_| "the order desk's client could not be built".to_owned())?,
            client_id: client_id.to_owned(),
            access_token: access_token.to_owned(),
            base: base.to_owned(),
        })
    }

    pub(crate) fn live(client_id: &str, access_token: &str) -> Result<Self, String> {
        Self::new(client_id, access_token, API_BASE)
    }

    pub(crate) fn client_id(&self) -> &str {
        &self.client_id
    }

    pub(crate) async fn place(&self, placement: &Placement, pacer: &Pacer) -> Outcome {
        let body = match serde_json::to_string(placement) {
            Ok(body) => body,
            Err(error) => {
                return Outcome::Rejected {
                    order_id: None,
                    code: None,
                    detail: format!(
                        "the placement could not be encoded, so none was sent: {error}"
                    ),
                };
            }
        };
        if !pacer.permit(Bucket::Order, Priority::Critical).await {
            return Outcome::Rejected {
                order_id: None,
                code: None,
                detail: "the rate pacer is gone, so no order was sent".to_owned(),
            };
        }
        match self.call(Method::POST, "/orders", Some(body)).await {
            Ok((status, text)) => read_placement(status, &text),
            Err(detail) => Outcome::Unknown { detail },
        }
    }

    pub(crate) async fn cancel(&self, order_id: &str, pacer: &Pacer) -> Withdrawal {
        if !pacer.permit(Bucket::Order, Priority::Critical).await {
            return Withdrawal::Refused("the rate pacer is gone, so no cancel was sent".to_owned());
        }
        match self
            .call(Method::DELETE, &format!("/orders/{order_id}"), None)
            .await
        {
            Ok((status, text)) => read_withdrawal(status, &text),
            Err(detail) => Withdrawal::Unknown(detail),
        }
    }

    async fn call(
        &self,
        method: Method,
        path: &str,
        body: Option<String>,
    ) -> Result<(u16, String), String> {
        let mut request = self
            .client
            .request(method, format!("{}{path}", self.base))
            .header("Accept", "application/json")
            .header("access-token", &self.access_token)
            .header("client-id", &self.client_id);
        if let Some(body) = body {
            request = request
                .header("Content-Type", "application/json")
                .body(body);
        }
        let response = request
            .send()
            .await
            .map_err(|error| format!("the call to {path} did not complete: {error}"))?;
        let status = response.status().as_u16();
        let bytes = response
            .bytes()
            .await
            .map_err(|error| format!("the reply from {path} could not be received: {error}"))?;
        if bytes.len() > MAX_RESPONSE_BYTES {
            return Err(format!(
                "the reply from {path} was {} bytes, past the {MAX_RESPONSE_BYTES} limit",
                bytes.len()
            ));
        }
        Ok((status, String::from_utf8_lossy(&bytes).into_owned()))
    }
}

pub(crate) fn read_withdrawal(http_status: u16, body: &str) -> Withdrawal {
    let parsed = serde_json::from_str::<Value>(body).ok();
    let error = parsed.as_ref().and_then(error_text);
    let order_id = parsed
        .as_ref()
        .and_then(|found| present(found, &ORDER_ID_KEYS));
    let stated = Stated::of(
        parsed
            .as_ref()
            .and_then(|found| present(found, &STATUS_KEYS)),
    );
    match (http_status, order_id, stated) {
        (200..=299, Some(order_id), Stated::Known(Status::Cancelled)) => {
            Withdrawal::Cancelled { order_id }
        }
        (400..=499, _, _) => {
            Withdrawal::Refused(error.unwrap_or_else(|| {
                format!("HTTP {http_status} refused the cancel: {}", clip(body))
            }))
        }
        _ => Withdrawal::Unknown(error.unwrap_or_else(|| {
            format!(
                "HTTP {http_status} did not confirm the cancel: {}",
                clip(body)
            )
        })),
    }
}

#[cfg(test)]
#[path = "../../../tests/dhan_api/orders/desk.rs"]
mod tests;
