use crate::dhan::orders::reply::Status;

pub(crate) const REFUSED_UNVERIFIED: &[&str] = &[
    "margin",
    "fund",
    "insufficient",
    "balance",
    "collateral",
    "blocked",
    "suspend",
    "inactive",
    "dormant",
    "not allowed",
    "not permitted",
    "not enabled",
    "restricted",
    "banned",
    "ban period",
    "prohibited",
    "surveillance",
    "whitelist",
    "static ip",
    "invalid",
    "freeze",
    "lot size",
    "multiple of",
    "tick size",
    "token",
    "unauthori",
    "authenticat",
    "physical",
    "delivery",
];

pub(crate) const COULD_NOT_FILL_UNVERIFIED: &[&str] = &[
    "price band",
    "price range",
    "price out of",
    "price is out",
    "execution range",
    "circuit",
    "dpr",
    "lpp",
    "price protection",
    "market protection",
    "liquidity",
    "no counter",
    "counterparty",
    "counter party",
];

pub(crate) const RATE_LIMITED: &str = "DH-904";
const ORDER_ERROR: &str = "DH-906";
const READ_FIRST_CODES: [&str; 2] = ["DH-908", "DH-909"];

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Ending {
    Placement {
        code: Option<String>,
        reason: Option<String>,
    },
    Status {
        status: Status,
        code: Option<String>,
        reason: Option<String>,
        requested: bool,
        confirmed: bool,
    },
    PaperShort,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Class {
    Retry,
    Rewind,
    ReadFirst,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Reading {
    Refused,
    CouldNotFill,
    Unrecognised,
}

pub(crate) fn classify(ending: &Ending) -> Class {
    match ending {
        Ending::PaperShort => Class::Retry,
        Ending::Placement { code, reason } => placement(code.as_deref(), reason.as_deref()),
        Ending::Status {
            status,
            code,
            reason,
            requested,
            confirmed,
        } => match status {
            Status::Expired => Class::Retry,
            Status::Cancelled if !requested => Class::Retry,
            Status::Rejected => match reading(code.as_deref(), reason.as_deref()) {
                Reading::CouldNotFill => Class::Retry,
                Reading::Refused => Class::Rewind,
                Reading::Unrecognised if *confirmed => Class::Rewind,
                Reading::Unrecognised => Class::ReadFirst,
            },
            Status::Transit => Class::ReadFirst,
            Status::Cancelled | Status::Pending | Status::PartTraded | Status::Traded => {
                Class::Rewind
            }
        },
    }
}

pub(crate) fn reading(code: Option<&str>, reason: Option<&str>) -> Reading {
    let said = [code, reason]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase();
    let names = |listed: &[&str]| listed.iter().any(|marker| said.contains(marker));
    if names(REFUSED_UNVERIFIED) {
        Reading::Refused
    } else if names(COULD_NOT_FILL_UNVERIFIED) {
        Reading::CouldNotFill
    } else {
        Reading::Unrecognised
    }
}

fn placement(code: Option<&str>, reason: Option<&str>) -> Class {
    match code {
        Some(RATE_LIMITED) => Class::Retry,
        Some(code) if READ_FIRST_CODES.contains(&code) => Class::ReadFirst,
        Some(ORDER_ERROR) if reading(None, reason) == Reading::CouldNotFill => Class::Retry,
        Some(_) | None => Class::Rewind,
    }
}

#[cfg(test)]
#[path = "../../../tests/box_arbitrage/execution/retry.rs"]
mod tests;
