use anyhow::{Result, bail};
use hmac::{Hmac, Mac};
use sha1::Sha1;

pub(crate) const STEP_SECONDS: u64 = 30;
const DIGITS: u32 = 6;
const BASE32_ALPHABET: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

pub(crate) fn decode_base32(value: &str) -> Result<Vec<u8>> {
    let mut bits = 0u32;
    let mut width = 0u32;
    let mut bytes = Vec::new();

    for character in value.chars().filter(|c| !c.is_whitespace() && *c != '=') {
        let index = match character.to_ascii_uppercase() {
            letter @ 'A'..='Z' => letter as u32 - 'A' as u32,
            digit @ '2'..='7' => digit as u32 - '2' as u32 + 26,
            other => bail!("the TOTP seed contains {other:?}, which is not base32"),
        };
        bits = (bits << 5) | index;
        width += 5;
        if width >= 8 {
            width -= 8;
            bytes.push((bits >> width) as u8);
        }
    }

    if bytes.is_empty() {
        bail!("the TOTP seed decoded to no bytes");
    }
    Ok(bytes)
}

pub(crate) fn encode_base32(bytes: &[u8]) -> String {
    let mut encoded = String::with_capacity(bytes.len().div_ceil(5) * 8);
    let mut bits = 0u32;
    let mut width = 0u32;
    for byte in bytes {
        bits = (bits << 8) | u32::from(*byte);
        width += 8;
        while width >= 5 {
            width -= 5;
            encoded.push(BASE32_ALPHABET[((bits >> width) & 31) as usize] as char);
        }
    }
    if width > 0 {
        encoded.push(BASE32_ALPHABET[((bits << (5 - width)) & 31) as usize] as char);
    }
    encoded
}

pub(crate) const fn step_of(unix_seconds: u64) -> u64 {
    unix_seconds / STEP_SECONDS
}

pub(crate) fn code_for_step(secret: &[u8], step: u64) -> String {
    let mut mac = <Hmac<Sha1>>::new_from_slice(secret).expect("HMAC accepts any key length");
    mac.update(&step.to_be_bytes());
    let digest = mac.finalize().into_bytes();

    let offset = (digest[digest.len() - 1] & 0x0f) as usize;
    let truncated = u32::from_be_bytes([
        digest[offset] & 0x7f,
        digest[offset + 1],
        digest[offset + 2],
        digest[offset + 3],
    ]);

    let modulus = 10u32.pow(DIGITS);
    format!("{:0width$}", truncated % modulus, width = DIGITS as usize)
}

pub(crate) fn code_at(secret: &[u8], unix_seconds: u64) -> String {
    code_for_step(secret, step_of(unix_seconds))
}

pub(crate) const fn seconds_remaining(unix_seconds: u64) -> u64 {
    STEP_SECONDS - (unix_seconds % STEP_SECONDS)
}

pub(crate) fn now_seconds() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}

#[cfg(test)]
#[path = "../tests/otp/codes.rs"]
mod tests;
