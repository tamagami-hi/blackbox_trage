use reqwest::StatusCode;

const ACCOUNT_DENIALS: [&str; 3] = ["DH-901", "DH-902", "DH-903"];

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Refusal {
    Throttled(String),
    Denied(String),
    Failed(String),
}

pub(crate) fn denies_account(status: StatusCode, reply: &str) -> bool {
    status != StatusCode::TOO_MANY_REQUESTS
        && (matches!(status, StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN)
            || ACCOUNT_DENIALS.iter().any(|code| reply.contains(code)))
}

impl Refusal {
    pub(crate) fn of_status(status: StatusCode, detail: String) -> Self {
        if status == StatusCode::TOO_MANY_REQUESTS {
            Self::Throttled(detail)
        } else if denies_account(status, &detail) {
            Self::Denied(detail)
        } else {
            Self::Failed(detail)
        }
    }

    pub(crate) const fn throttled(&self) -> bool {
        matches!(self, Self::Throttled(_))
    }

    pub(crate) const fn denied(&self) -> bool {
        matches!(self, Self::Denied(_))
    }

    pub(crate) fn detail(&self) -> &str {
        match self {
            Self::Throttled(detail) | Self::Denied(detail) | Self::Failed(detail) => detail,
        }
    }

    pub(crate) fn into_detail(self) -> String {
        match self {
            Self::Throttled(detail) | Self::Denied(detail) | Self::Failed(detail) => detail,
        }
    }
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.detail())
    }
}

impl std::error::Error for Refusal {}

#[cfg(test)]
#[path = "../../tests/dhan/rate_limit.rs"]
mod tests;
