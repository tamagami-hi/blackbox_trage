use anyhow::{Context, Result, bail};

use super::types::is_valid_token;

const URL_VARIABLE: &str = "BROKER_LOGIN_URL";
const CF_ID_VARIABLE: &str = "BROKER_LOGIN_CF_CLIENT_ID";
const CF_SECRET_VARIABLE: &str = "BROKER_LOGIN_CF_CLIENT_SECRET";
const CLIENT_VARIABLE: &str = "DHAN_CLIENT_ID";
const SEED_VARIABLE: &str = "DHAN_TOKEN_API_SEED";
const MIN_SEED_BYTES: usize = 10;
const SERVICE_DOMAIN: &str = ".beonedge.in";

pub(crate) type Lookup<'held> = &'held dyn Fn(&str) -> Option<String>;

fn read(lookup: Lookup<'_>, name: &str) -> Result<String> {
    lookup(name).with_context(|| format!("Missing {name}"))
}

pub(crate) fn env_lookup(name: &str) -> Option<String> {
    std::env::var(name).ok()
}

pub(crate) fn problems(lookup: Lookup<'_>) -> Vec<String> {
    [
        Service::from_lookup(lookup).err(),
        Seeded::from_lookup(lookup).err(),
    ]
    .into_iter()
    .flatten()
    .map(|error| format!("{error:#}"))
    .collect()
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

    pub(crate) fn from_lookup(lookup: Lookup<'_>) -> Result<Self> {
        Self::checked(
            &read(lookup, URL_VARIABLE)?,
            &read(lookup, CF_ID_VARIABLE)?,
            &read(lookup, CF_SECRET_VARIABLE)?,
        )
    }

    pub(crate) fn from_env() -> Result<Self> {
        Self::from_lookup(&env_lookup)
    }
}

pub(crate) struct Seeded {
    pub(crate) client_id: String,
    pub(crate) seed: Vec<u8>,
}

impl Seeded {
    pub(crate) fn checked(client_id: &str, seed: &str) -> Result<Self> {
        if client_id.is_empty() || !client_id.bytes().all(|byte| byte.is_ascii_alphanumeric()) {
            bail!("{CLIENT_VARIABLE} must be alphanumeric");
        }
        let decoded = crate::otp::decode_base32(seed)
            .map_err(|_| anyhow::anyhow!("{SEED_VARIABLE} is not base32"))?;
        if decoded.len() < MIN_SEED_BYTES {
            bail!("{SEED_VARIABLE} must decode to at least {MIN_SEED_BYTES} bytes");
        }
        Ok(Self {
            client_id: client_id.to_owned(),
            seed: decoded,
        })
    }

    pub(crate) fn from_lookup(lookup: Lookup<'_>) -> Result<Self> {
        Self::checked(
            &read(lookup, CLIENT_VARIABLE)?,
            &read(lookup, SEED_VARIABLE)?,
        )
    }

    pub(crate) fn from_env() -> Result<Self> {
        Self::from_lookup(&env_lookup)
    }
}

#[cfg(test)]
#[path = "../../../tests/dhan/token/config.rs"]
mod tests;
