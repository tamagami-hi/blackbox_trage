use std::time::Duration;

use reqwest::Client;
use serde_json::Value;

use super::pacing::{Bucket, Pacer, Priority};
use crate::dhan_api::dhan_rest_polls::API_BASE;
use crate::market::clock;

pub(crate) const DECLARED_VARIABLE: &str = "DHAN_STATIC_IP";
const PATH: &str = "/ip/getIP";
const HTTP_TIMEOUT_SECONDS: u64 = 10;
const MAX_RESPONSE_BYTES: usize = 8 * 1024;
const LOCKED_DAYS: i64 = 7;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Slot {
    Primary,
    Secondary,
}

impl Slot {
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Primary => "primary",
            Self::Secondary => "secondary",
        }
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct Whitelist {
    pub(crate) primary: Option<String>,
    pub(crate) secondary: Option<String>,
    pub(crate) primary_open_from: Option<String>,
    pub(crate) secondary_open_from: Option<String>,
}

impl Whitelist {
    fn address(&self, slot: Slot) -> Option<&str> {
        match slot {
            Slot::Primary => self.primary.as_deref(),
            Slot::Secondary => self.secondary.as_deref(),
        }
    }

    fn open_from(&self, slot: Slot) -> Option<&str> {
        match slot {
            Slot::Primary => self.primary_open_from.as_deref(),
            Slot::Secondary => self.secondary_open_from.as_deref(),
        }
    }

    fn recorded(&self) -> String {
        let of = |slot: Slot| {
            format!(
                "{} {}, changeable from {}",
                slot.label(),
                self.address(slot).unwrap_or("unset"),
                self.open_from(slot).unwrap_or("an unstated date")
            )
        };
        format!("{}; {}", of(Slot::Primary), of(Slot::Secondary))
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Assertion {
    Whitelisted {
        slot: Slot,
        address: String,
        open_from: Option<String>,
    },
    Mismatch {
        declared: String,
        recorded: String,
        soonest_change: Option<String>,
    },
    Undeclared {
        recorded: String,
    },
    Unreadable {
        detail: String,
    },
}

impl Assertion {
    pub(crate) const fn permits_placement(&self) -> bool {
        matches!(self, Self::Whitelisted { .. })
    }

    pub(crate) fn describe(&self) -> String {
        match self {
            Self::Whitelisted {
                slot,
                address,
                open_from,
            } => format!(
                "this box's {} is whitelisted as Dhan's {} address{}",
                address,
                slot.label(),
                open_from
                    .as_ref()
                    .map_or_else(String::new, |date| format!(", changeable from {date}"))
            ),
            Self::Mismatch {
                declared,
                recorded,
                soonest_change,
            } => format!(
                "{DECLARED_VARIABLE} is {declared} and Dhan has neither address on record: \
                 {recorded}. Order placement is refused until they agree{}",
                soonest_change.as_ref().map_or_else(
                    || ". Dhan stated no date from which either may be changed".to_owned(),
                    |date| format!(
                        ", and the earliest either may be changed is {date}, so this cannot be \
                         corrected before then"
                    )
                )
            ),
            Self::Undeclared { recorded } => format!(
                "{DECLARED_VARIABLE} is not set, so nothing can be asserted about this box's \
                 address. Dhan has {recorded}"
            ),
            Self::Unreadable { detail } => format!(
                "the whitelist could not be read, so it is unknown rather than wrong: {detail}"
            ),
        }
    }
}

pub(crate) fn declared() -> Option<String> {
    std::env::var(DECLARED_VARIABLE)
        .ok()
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
}

pub(crate) fn read_whitelist(http_status: u16, body: &str) -> Result<Whitelist, String> {
    if !(200..300).contains(&http_status) {
        return Err(format!("HTTP {http_status}: {}", clipped(body)));
    }
    let parsed: Value = serde_json::from_str(body)
        .map_err(|_| format!("HTTP {http_status} carried no JSON: {}", clipped(body)))?;
    let whitelist = Whitelist {
        primary: text(&parsed, "primaryIP"),
        secondary: text(&parsed, "secondaryIP"),
        primary_open_from: text(&parsed, "modifyDatePrimary"),
        secondary_open_from: text(&parsed, "modifyDateSecondary"),
    };
    if whitelist.primary.is_none() && whitelist.secondary.is_none() {
        return Err(format!(
            "HTTP {http_status} named no whitelisted address: {}",
            clipped(body)
        ));
    }
    Ok(whitelist)
}

pub(crate) fn assert_against(declared: Option<&str>, whitelist: &Whitelist) -> Assertion {
    let Some(declared) = declared else {
        return Assertion::Undeclared {
            recorded: whitelist.recorded(),
        };
    };
    for slot in [Slot::Primary, Slot::Secondary] {
        if whitelist.address(slot) == Some(declared) {
            return Assertion::Whitelisted {
                slot,
                address: declared.to_owned(),
                open_from: whitelist.open_from(slot).map(ToOwned::to_owned),
            };
        }
    }
    Assertion::Mismatch {
        declared: declared.to_owned(),
        recorded: whitelist.recorded(),
        soonest_change: soonest(whitelist),
    }
}

pub(crate) fn days_until(date: &str, now_seconds: i64) -> Option<i64> {
    let day = clock::day_number_of(date).ok()?;
    Some(day - clock::ist_day_number(now_seconds))
}

pub(crate) fn locked_note(date: &str, now_seconds: i64) -> String {
    match days_until(date, now_seconds) {
        Some(days) if days > 0 => format!(
            "{date} is {days} day(s) away; a whitelisted address cannot be changed for \
             {LOCKED_DAYS} days after it is set"
        ),
        Some(_) => format!("{date} has passed, so the address can be changed now"),
        None => format!("{date} is not a date this can read"),
    }
}

fn soonest(whitelist: &Whitelist) -> Option<String> {
    let mut dates: Vec<&str> = [Slot::Primary, Slot::Secondary]
        .into_iter()
        .filter_map(|slot| whitelist.open_from(slot))
        .collect();
    dates.sort_unstable();
    dates.first().map(|date| (*date).to_owned())
}

fn text(parsed: &Value, key: &str) -> Option<String> {
    match parsed.get(key) {
        Some(Value::String(found)) => {
            let trimmed = found.trim();
            (!trimmed.is_empty()).then(|| trimmed.to_owned())
        }
        _ => None,
    }
}

fn clipped(body: &str) -> String {
    let flat = body.split_whitespace().collect::<Vec<&str>>().join(" ");
    flat.chars().take(160).collect()
}

pub(crate) async fn fetch(
    client_id: &str,
    access_token: &str,
    base: &str,
    pacer: &Pacer,
) -> Assertion {
    if !pacer.permit(Bucket::NonTrading, Priority::Background).await {
        return Assertion::Unreadable {
            detail: "the rate pacer is gone, so the whitelist cannot be read".to_owned(),
        };
    }
    let client = match Client::builder()
        .timeout(Duration::from_secs(HTTP_TIMEOUT_SECONDS))
        .build()
    {
        Ok(client) => client,
        Err(_) => {
            return Assertion::Unreadable {
                detail: "the whitelist client could not be built".to_owned(),
            };
        }
    };
    let response = client
        .get(format!("{base}{PATH}"))
        .header("Accept", "application/json")
        .header("access-token", access_token)
        .header("client-id", client_id)
        .send()
        .await;
    let outcome = match response {
        Ok(response) => {
            let status = response.status().as_u16();
            match response.bytes().await {
                Ok(bytes) if bytes.len() > MAX_RESPONSE_BYTES => Err(format!(
                    "the whitelist answered {} bytes, past the {MAX_RESPONSE_BYTES} limit",
                    bytes.len()
                )),
                Ok(bytes) => read_whitelist(status, &String::from_utf8_lossy(&bytes)),
                Err(error) => Err(format!("the whitelist response was cut short: {error}")),
            }
        }
        Err(error) => Err(format!("the whitelist request failed: {error}")),
    };
    match outcome {
        Ok(whitelist) => assert_against(declared().as_deref(), &whitelist),
        Err(detail) => Assertion::Unreadable { detail },
    }
}

pub(crate) async fn assert_live(client_id: &str, access_token: &str, pacer: &Pacer) -> Assertion {
    fetch(client_id, access_token, API_BASE, pacer).await
}

#[cfg(test)]
#[path = "../../tests/dhan_api/static_ip.rs"]
mod tests;
