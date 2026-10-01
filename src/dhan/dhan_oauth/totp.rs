use anyhow::{Context, Result};

use crate::otp::{code_at, decode_base32, now_seconds, seconds_remaining};

use super::types::Account;

pub(crate) fn current_code() -> Result<(String, u64)> {
    current_code_of(Account::Trading)
}

pub(crate) fn current_code_of(account: Account) -> Result<(String, u64)> {
    let variable = account.variable("TOTP_SECRET");
    let configured = std::env::var(&variable)
        .map_err(|_| anyhow::anyhow!("Missing {variable}; the login cannot pass 2FA"))?;
    let secret = decode_base32(&configured).with_context(|| format!("{variable} is unusable"))?;
    let now = now_seconds();
    Ok((code_at(&secret, now), seconds_remaining(now)))
}

pub(crate) fn is_configured() -> bool {
    is_configured_for(Account::Trading)
}

pub(crate) fn is_configured_for(account: Account) -> bool {
    std::env::var(account.variable("TOTP_SECRET"))
        .ok()
        .is_some_and(|value| decode_base32(&value).is_ok())
}
