use std::time::Duration;

use crate::dhan::depth_ws::TOO_MANY_CONNECTIONS;

pub(crate) const FIRST_ATTEMPT_WAIT: Duration = Duration::from_secs(1);
pub(crate) const SECOND_ATTEMPT_WAIT: Duration = Duration::from_secs(2);
pub(crate) const MARKET_HOURS_WAIT: Duration = Duration::from_secs(5);
pub(crate) const RETRY_STEPS_EVIDENCE: &str = "feed-retry-1s-2s-then-5s-build-choice-feed-14";
pub(crate) const SETTLED_MILLIS: i64 = 5_000;
pub(crate) const SETTLED_EVIDENCE: &str = "feed-settled-after-5s-build-choice-feed-14";
pub(crate) const LOGIN_LOOP_MILLIS: i64 = 120_000;
pub(crate) const LOGIN_LOOP_EVIDENCE: &str = "one-relogin-per-2min-build-choice-totp-lockout";

pub(crate) const INTERNAL_SERVER_ERROR: i16 = 800;
pub(crate) const DATA_APIS_NOT_SUBSCRIBED: i16 = 806;
pub(crate) const ACCESS_TOKEN_EXPIRED: i16 = 807;
pub(crate) const AUTHENTICATION_FAILED: i16 = 808;
pub(crate) const ACCESS_TOKEN_INVALID: i16 = 809;
pub(crate) const CLIENT_ID_INVALID: i16 = 810;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Ended {
    WindowClosed,
    Closed { detail: String, settled: bool },
    Lost { detail: String, settled: bool },
    Disconnected { code: i16, detail: String },
    NeverOpened(String),
}

impl Ended {
    pub(crate) fn lost(detail: impl Into<String>, settled: bool) -> Self {
        Self::Lost {
            detail: detail.into(),
            settled,
        }
    }

    pub(crate) fn opened_the_socket(&self) -> bool {
        !matches!(self, Self::NeverOpened(_))
    }

    pub(crate) fn settled(&self) -> bool {
        match self {
            Self::WindowClosed | Self::Disconnected { .. } => true,
            Self::Closed { settled, .. } | Self::Lost { settled, .. } => *settled,
            Self::NeverOpened(_) => false,
        }
    }

    pub(crate) fn detail(&self) -> String {
        match self {
            Self::WindowClosed => "the trading day's feed window ended".to_owned(),
            Self::Closed { detail, .. } | Self::Lost { detail, .. } | Self::NeverOpened(detail) => {
                detail.clone()
            }
            Self::Disconnected { code, detail } => {
                format!("Dhan sent disconnect code {code}: {detail}")
            }
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Cycled {
    Feed(Ended),
    Parked,
    LoginFailed(String),
    UniverseFailed(String),
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Standing {
    pub(crate) failed_attempts: u32,
    pub(crate) market_open: bool,
    pub(crate) forced_login_ms_ago: Option<i64>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Recovery {
    AtOnce,
    After(Duration),
    Backoff,
    FreshLogin,
    StopAndAlert(String),
}

pub(crate) const fn failed_attempt_wait(failed_attempts: u32) -> Duration {
    match failed_attempts {
        0 => FIRST_ATTEMPT_WAIT,
        1 => SECOND_ATTEMPT_WAIT,
        _ => MARKET_HOURS_WAIT,
    }
}

fn stopped_by(code: i16) -> String {
    let meaning = match code {
        DATA_APIS_NOT_SUBSCRIBED => "the account's data APIs are not subscribed",
        AUTHENTICATION_FAILED => "authentication failed",
        CLIENT_ID_INVALID => "the client id is invalid",
        _ => "Dhan refused the connection",
    };
    format!(
        "Dhan closed the feed with code {code}: {meaning}. Reconnecting cannot fix it, and Dhan \
         warns that further requests may result in the user being blocked, so the engine stops \
         retrying until the operator acts"
    )
}

fn stopped_looping(code: i16) -> String {
    format!(
        "Dhan closed the feed with code {code} again within {}s of a fresh login \
         ({LOGIN_LOOP_EVIDENCE}), so the token is not what is wrong. Logging in again would repeat \
         the TOTP, which has locked this account out before, and Dhan warns that further requests \
         may result in the user being blocked",
        LOGIN_LOOP_MILLIS / 1_000
    )
}

fn after_a_failed_attempt(standing: &Standing) -> Recovery {
    if standing.market_open {
        Recovery::After(failed_attempt_wait(standing.failed_attempts))
    } else {
        Recovery::Backoff
    }
}

pub(crate) fn recovery_of(cycled: &Cycled, standing: &Standing) -> Recovery {
    match cycled {
        Cycled::Parked | Cycled::Feed(Ended::WindowClosed) => Recovery::Backoff,
        Cycled::LoginFailed(_) | Cycled::UniverseFailed(_) => Recovery::Backoff,
        Cycled::Feed(Ended::Closed { settled, .. } | Ended::Lost { settled, .. }) => {
            if *settled {
                Recovery::AtOnce
            } else {
                after_a_failed_attempt(standing)
            }
        }
        Cycled::Feed(Ended::NeverOpened(_)) => after_a_failed_attempt(standing),
        Cycled::Feed(Ended::Disconnected { code, .. }) => match *code {
            ACCESS_TOKEN_EXPIRED | ACCESS_TOKEN_INVALID => {
                if standing
                    .forced_login_ms_ago
                    .is_some_and(|ago| ago <= LOGIN_LOOP_MILLIS)
                {
                    Recovery::StopAndAlert(stopped_looping(*code))
                } else {
                    Recovery::FreshLogin
                }
            }
            DATA_APIS_NOT_SUBSCRIBED | AUTHENTICATION_FAILED | CLIENT_ID_INVALID => {
                Recovery::StopAndAlert(stopped_by(*code))
            }
            TOO_MANY_CONNECTIONS | INTERNAL_SERVER_ERROR => Recovery::AtOnce,
            _ => Recovery::AtOnce,
        },
    }
}

#[cfg(test)]
#[path = "../../../tests/server/engine/recovery.rs"]
mod tests;
