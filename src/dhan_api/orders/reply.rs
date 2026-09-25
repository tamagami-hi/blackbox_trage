use serde_json::Value;

const MAX_DETAIL_CHARS: usize = 200;
const ORDER_ID_KEYS: [&str; 2] = ["orderId", "order_id"];
const STATUS_KEYS: [&str; 2] = ["orderStatus", "order_status"];
const CODE_KEYS: [&str; 2] = ["errorCode", "error_code"];
const ERROR_KEYS: [&str; 6] = [
    "errorMessage",
    "error_message",
    "errorCode",
    "error_code",
    "errorType",
    "error_type",
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Status {
    Transit,
    Pending,
    PartTraded,
    Traded,
    Cancelled,
    Rejected,
    Expired,
}

impl Status {
    fn of(text: &str) -> Option<Self> {
        match text.trim().to_ascii_uppercase().as_str() {
            "TRANSIT" => Some(Self::Transit),
            "PENDING" => Some(Self::Pending),
            "PART_TRADED" => Some(Self::PartTraded),
            "TRADED" => Some(Self::Traded),
            "CANCELLED" => Some(Self::Cancelled),
            "REJECTED" => Some(Self::Rejected),
            "EXPIRED" => Some(Self::Expired),
            _ => None,
        }
    }

    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Transit => "TRANSIT",
            Self::Pending => "PENDING",
            Self::PartTraded => "PART_TRADED",
            Self::Traded => "TRADED",
            Self::Cancelled => "CANCELLED",
            Self::Rejected => "REJECTED",
            Self::Expired => "EXPIRED",
        }
    }

    pub(crate) const fn at_exchange(self) -> bool {
        !matches!(self, Self::Transit)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Stated {
    Known(Status),
    Unrecognised(String),
    Absent,
}

impl Stated {
    pub(super) fn of(text: Option<String>) -> Self {
        match text {
            Some(text) => match Status::of(&text) {
                Some(status) => Self::Known(status),
                None => Self::Unrecognised(clip(&text)),
            },
            None => Self::Absent,
        }
    }

    pub(crate) fn describe(&self) -> String {
        match self {
            Self::Known(status) => format!(
                "{}, {}",
                status.label(),
                if status.at_exchange() {
                    "which the exchange has seen"
                } else {
                    "which only Dhan has seen"
                }
            ),
            Self::Unrecognised(text) => format!("an unrecognised status {text:?}"),
            Self::Absent => "no status at all".to_owned(),
        }
    }

    pub(crate) fn text(&self) -> Option<String> {
        match self {
            Self::Known(status) => Some(status.label().to_owned()),
            Self::Unrecognised(text) => Some(text.clone()),
            Self::Absent => None,
        }
    }

    pub(crate) fn rejected(&self) -> bool {
        matches!(self, Self::Known(Status::Rejected))
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Outcome {
    Accepted {
        order_id: String,
        stated: Stated,
    },
    Rejected {
        order_id: Option<String>,
        code: Option<String>,
        detail: String,
    },
    Unknown {
        detail: String,
    },
}

impl Outcome {
    pub(crate) fn describe(&self) -> String {
        match self {
            Self::Accepted { order_id, stated } => {
                format!("accepted as order {order_id} with {}", stated.describe())
            }
            Self::Rejected {
                order_id, detail, ..
            } => match order_id {
                Some(order_id) => format!("rejected as order {order_id}: {detail}"),
                None => format!("rejected before it became an order: {detail}"),
            },
            Self::Unknown { detail } => format!("unknown, so it must be reconciled: {detail}"),
        }
    }
}

pub(crate) fn read_placement(http_status: u16, body: &str) -> Outcome {
    if body.trim().is_empty() {
        return Outcome::Unknown {
            detail: format!("HTTP {http_status} carried no body"),
        };
    }
    let Ok(parsed) = serde_json::from_str::<Value>(body) else {
        return Outcome::Unknown {
            detail: format!("HTTP {http_status} carried no JSON: {}", clip(body)),
        };
    };

    let order_id = text_of(&parsed, &ORDER_ID_KEYS).filter(|found| !found.is_empty());
    let stated = Stated::of(text_of(&parsed, &STATUS_KEYS).filter(|found| !found.is_empty()));
    let error = error_text(&parsed);
    let code = text_of(&parsed, &CODE_KEYS).filter(|found| !found.is_empty());

    match order_id {
        Some(order_id) if stated.rejected() => Outcome::Rejected {
            code,
            detail: error.unwrap_or_else(|| {
                format!("HTTP {http_status} rejected the order without naming a reason")
            }),
            order_id: Some(order_id),
        },
        Some(order_id) => Outcome::Accepted { order_id, stated },
        None => match error {
            Some(detail) if (400..500).contains(&http_status) => Outcome::Rejected {
                order_id: None,
                code,
                detail,
            },
            Some(detail) => Outcome::Unknown { detail },
            None => Outcome::Unknown {
                detail: format!("HTTP {http_status} named no order: {}", clip(body)),
            },
        },
    }
}

pub(super) fn text_of(parsed: &Value, keys: &[&str]) -> Option<String> {
    keys.iter().find_map(|key| match parsed.get(*key) {
        Some(Value::String(found)) => Some(found.trim().to_owned()),
        Some(Value::Number(found)) => Some(found.to_string()),
        _ => None,
    })
}

pub(super) fn error_text(parsed: &Value) -> Option<String> {
    let found: Vec<String> = ERROR_KEYS
        .iter()
        .filter_map(|key| {
            text_of(parsed, &[key])
                .filter(|text| !text.is_empty())
                .map(|text| format!("{key} {text}"))
        })
        .collect();
    (!found.is_empty()).then(|| clip(&found.join(", ")))
}

pub(super) fn clip(text: &str) -> String {
    let spaced: String = text
        .chars()
        .map(|found| if found.is_control() { ' ' } else { found })
        .collect();
    let flattened = spaced.split_whitespace().collect::<Vec<&str>>().join(" ");
    if flattened.chars().count() <= MAX_DETAIL_CHARS {
        return flattened;
    }
    let kept: String = flattened.chars().take(MAX_DETAIL_CHARS).collect();
    format!("{kept}...")
}

#[cfg(test)]
#[path = "../../../tests/dhan_api/orders/reply.rs"]
mod tests;
