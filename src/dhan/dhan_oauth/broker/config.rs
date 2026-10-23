use anyhow::{Context, Result, bail};

use super::super::types::{Account, is_valid_token};

const MODE_VARIABLE: &str = "DHAN_AUTH_MODE";
const URL_VARIABLE: &str = "BROKER_LOGIN_URL";
const CF_ID_VARIABLE: &str = "BROKER_LOGIN_CF_CLIENT_ID";
const CF_SECRET_VARIABLE: &str = "BROKER_LOGIN_CF_CLIENT_SECRET";
const MIN_SEED_BYTES: usize = 10;
const SERVICE_DOMAIN: &str = ".beonedge.in";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum AuthMode {
    OAuth,
    BrokerLogin,
}

impl AuthMode {
    pub(crate) fn parse(raw: Option<&str>) -> Result<Self> {
        match raw.map(str::trim) {
            None | Some("" | "oauth") => Ok(Self::OAuth),
            Some("broker_login") => Ok(Self::BrokerLogin),
            Some(other) => bail!("{MODE_VARIABLE} must be oauth or broker_login, not {other:?}"),
        }
    }

    pub(crate) fn current() -> Result<Self> {
        Self::parse(std::env::var(MODE_VARIABLE).ok().as_deref())
    }

    pub(crate) fn is_broker(self) -> bool {
        self == Self::BrokerLogin
    }

    pub(crate) fn describe(mode: Result<Self>) -> String {
        match mode {
            Ok(Self::OAuth) => "its own login (DHAN_AUTH_MODE=oauth)".to_owned(),
            Ok(Self::BrokerLogin) => {
                "fetched from the broker login service, one account (DHAN_AUTH_MODE=broker_login)"
                    .to_owned()
            }
            Err(error) => format!("refused: {error:#}"),
        }
    }
}

pub(crate) struct Service {
    pub(crate) url: String,
    pub(crate) cf_client_id: String,
    pub(crate) cf_client_secret: String,
}

impl Service {
    pub(crate) fn checked(url: &str, cf_client_id: &str, cf_client_secret: &str) -> Result<Self> {
        let url = url.trim().trim_end_matches('/');
        let Some(host) = url.strip_prefix("https://") else {
            bail!("{URL_VARIABLE} must start with https://");
        };
        if host.is_empty() || host.contains(['/', '?', '#', '@', ':', ' ']) {
            bail!(
                "{URL_VARIABLE} must be https:// and a host, with no port, path, query or credentials"
            );
        }
        if !host.to_ascii_lowercase().ends_with(SERVICE_DOMAIN) {
            bail!("{URL_VARIABLE} must be a host under {SERVICE_DOMAIN}");
        }
        for (name, value) in [
            (CF_ID_VARIABLE, cf_client_id),
            (CF_SECRET_VARIABLE, cf_client_secret),
        ] {
            if !is_valid_token(value) {
                bail!("{name} must contain nonempty printable ASCII without whitespace");
            }
        }
        Ok(Self {
            url: url.to_owned(),
            cf_client_id: cf_client_id.to_owned(),
            cf_client_secret: cf_client_secret.to_owned(),
        })
    }

    pub(crate) fn from_env() -> Result<Self> {
        let read = |name: &str| std::env::var(name).with_context(|| format!("Missing {name}"));
        Self::checked(
            &read(URL_VARIABLE)?,
            &read(CF_ID_VARIABLE)?,
            &read(CF_SECRET_VARIABLE)?,
        )
    }
}

pub(crate) struct Seeded {
    pub(crate) client_id: String,
    pub(crate) seed: Vec<u8>,
}

impl Seeded {
    pub(crate) fn checked(account: Account, client_id: &str, seed: &str) -> Result<Self> {
        if client_id.is_empty() || !client_id.bytes().all(|byte| byte.is_ascii_alphanumeric()) {
            bail!("{} must be alphanumeric", account.variable("CLIENT_ID"));
        }
        let seed_variable = account.variable("TOKEN_API_SEED");
        let decoded = crate::otp::decode_base32(seed)
            .map_err(|_| anyhow::anyhow!("{seed_variable} is not base32"))?;
        if decoded.len() < MIN_SEED_BYTES {
            bail!("{seed_variable} must decode to at least {MIN_SEED_BYTES} bytes");
        }
        Ok(Self {
            client_id: client_id.to_owned(),
            seed: decoded,
        })
    }

    pub(crate) fn of(account: Account) -> Result<Self> {
        let read = |name: &str| {
            let variable = account.variable(name);
            std::env::var(&variable).with_context(|| format!("Missing {variable}"))
        };
        Self::checked(account, &read("CLIENT_ID")?, &read("TOKEN_API_SEED")?)
    }
}

#[cfg(test)]
#[path = "../../../../tests/dhan/dhan_oauth/broker/config.rs"]
mod tests;
