use anyhow::{Context, Result};

use crate::otp::{code_at, decode_base32, now_seconds, seconds_remaining};

const SECRET_VARIABLE: &str = "DHAN_TOTP_SECRET";

pub(crate) fn current_code() -> Result<(String, u64)> {
    let configured = std::env::var(SECRET_VARIABLE)
        .map_err(|_| anyhow::anyhow!("Missing {SECRET_VARIABLE}; the login cannot pass 2FA"))?;
    let secret =
        decode_base32(&configured).with_context(|| format!("{SECRET_VARIABLE} is unusable"))?;
    let now = now_seconds();
    Ok((code_at(&secret, now), seconds_remaining(now)))
}

pub(crate) fn is_configured() -> bool {
    std::env::var(SECRET_VARIABLE)
        .ok()
        .is_some_and(|value| decode_base32(&value).is_ok())
}
