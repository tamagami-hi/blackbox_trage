use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

pub(super) const EXPIRY_MARGIN_SECONDS: i64 = 60;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Account {
    Trading,
    Helper,
}

impl Account {
    const fn prefix(self) -> &'static str {
        match self {
            Self::Trading => "DHAN_",
            Self::Helper => "HELPER_DHAN_",
        }
    }

    pub(crate) fn variable(self, name: &str) -> String {
        format!("{}{name}", self.prefix())
    }
}

#[derive(Clone)]
pub(crate) struct DhanCredentials {
    pub(crate) client_id: String,
    pub(crate) access_token: String,
}

pub(crate) fn is_valid_token(value: &str) -> bool {
    !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_graphic())
}

pub(crate) struct Config {
    pub(super) client_id: String,
    pub(super) api_key: String,
    pub(super) api_secret: String,
}

impl Config {
    #[cfg(test)]
    pub(crate) fn new(client_id: &str, api_key: &str, api_secret: &str) -> Result<Self> {
        Self::checked(Account::Trading, client_id, api_key, api_secret)
    }

    fn checked(account: Account, client_id: &str, api_key: &str, api_secret: &str) -> Result<Self> {
        for (name, value) in [
            ("CLIENT_ID", client_id),
            ("API_KEY", api_key),
            ("API_SECRET", api_secret),
        ] {
            if !is_valid_token(value) {
                bail!(
                    "{} must contain nonempty printable ASCII without whitespace",
                    account.variable(name)
                );
            }
        }
        Ok(Self {
            client_id: client_id.into(),
            api_key: api_key.into(),
            api_secret: api_secret.into(),
        })
    }

    pub(crate) fn from_env() -> Result<Self> {
        Self::of(Account::Trading)
    }

    pub(crate) fn of(account: Account) -> Result<Self> {
        let read = |name: &str| {
            let variable = account.variable(name);
            std::env::var(&variable).with_context(|| format!("Missing {variable}"))
        };
        Self::checked(
            account,
            &read("CLIENT_ID")?,
            &read("API_KEY")?,
            &read("API_SECRET")?,
        )
    }
}

#[derive(Serialize, Deserialize)]
pub(crate) struct DhanSession {
    pub(super) client_id: String,
    pub(super) api_key: String,
    pub(super) access_token: String,
    pub(super) expires_at: i64,
    #[serde(default)]
    pub(super) obtained_at: i64,
}

impl From<DhanSession> for DhanCredentials {
    fn from(session: DhanSession) -> Self {
        Self {
            client_id: session.client_id,
            access_token: session.access_token,
        }
    }
}

#[derive(Deserialize)]
pub(super) struct ConsentResponse {
    #[serde(rename = "consentAppId")]
    pub(super) consent_id: String,
    pub(super) status: String,
    #[serde(rename = "consentAppStatus")]
    pub(super) consent_status: String,
}

#[derive(Deserialize)]
pub(super) struct TokenResponse {
    #[serde(rename = "dhanClientId")]
    pub(super) client_id: String,
    #[serde(rename = "accessToken")]
    pub(super) access_token: String,
    #[serde(rename = "expiryTime")]
    pub(super) expiry_time: String,
}

#[cfg(test)]
#[path = "../../../tests/dhan/dhan_oauth/types.rs"]
mod tests;
