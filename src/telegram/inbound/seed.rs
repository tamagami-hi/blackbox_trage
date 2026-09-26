use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

use crate::otp::{STEP_SECONDS, decode_base32, encode_base32};

const SEED_BYTES: usize = 20;
const ISSUER: &str = "blackbox_trage";
const QR_MIN_PIXELS: u32 = 240;

const ALREADY_ENROLLED: &str = "an authenticator is already enrolled and its code is never shown \
                                twice; reset it to enrol a new one";

static ENROLLED: AtomicBool = AtomicBool::new(false);
static WRITES: Mutex<()> = Mutex::new(());

#[derive(Clone, Copy)]
enum Replace {
    Always,
    Never,
}

#[derive(Serialize, Deserialize)]
struct Stored {
    secret: String,
    #[serde(default)]
    last_step: Option<u64>,
}

#[derive(Clone, Debug)]
pub(crate) struct Seed {
    pub(crate) secret: Vec<u8>,
    pub(crate) last_step: Option<u64>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct Enrolment {
    pub(crate) uri: String,
    pub(crate) secret: String,
    pub(crate) svg: String,
}

pub(crate) fn path() -> PathBuf {
    crate::config::data_path("data/secrets/telegram-totp.json")
}

pub(crate) fn is_enrolled() -> bool {
    ENROLLED.load(Ordering::Relaxed)
}

pub(crate) fn refresh_enrolled(path: &Path) -> bool {
    let enrolled = load(path).is_some();
    ENROLLED.store(enrolled, Ordering::Relaxed);
    enrolled
}

pub(crate) fn load(path: &Path) -> Option<Seed> {
    let bytes = std::fs::read(path).ok()?;
    let stored: Stored = serde_json::from_slice(&bytes).ok()?;
    let secret = decode_base32(&stored.secret).ok()?;
    Some(Seed {
        secret,
        last_step: stored.last_step,
    })
}

pub(crate) fn enrol(path: &Path, account: &str) -> Result<Enrolment> {
    if path.exists() {
        bail!(ALREADY_ENROLLED);
    }
    create(path, account, Replace::Never)
}

pub(crate) fn reset(path: &Path, account: &str) -> Result<Enrolment> {
    create(path, account, Replace::Always)
}

pub(crate) fn record_step(path: &Path, verified: &[u8], step: u64) -> Result<()> {
    let _held = WRITES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let seed = load(path).context("the enrolled authenticator seed is unreadable")?;
    if seed.secret != verified {
        bail!("the authenticator was reset while this code was being checked; nothing was done");
    }
    write(
        path,
        &Stored {
            secret: encode_base32(&seed.secret),
            last_step: Some(step),
        },
        Replace::Always,
    )
}

pub(crate) fn account_label() -> String {
    let host = std::env::var("DHAN_REDIRECT_URL")
        .ok()
        .and_then(|url| reqwest::Url::parse(&url).ok())
        .and_then(|url| url.host_str().map(str::to_owned))
        .unwrap_or_default();
    let label: String = host
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-'))
        .collect();
    if label.is_empty() {
        "engine".to_owned()
    } else {
        label
    }
}

pub(crate) fn uri(secret: &str, account: &str) -> String {
    format!(
        "otpauth://totp/{ISSUER}:{account}?secret={secret}&issuer={ISSUER}&algorithm=SHA1&digits=6&period={STEP_SECONDS}"
    )
}

fn create(path: &Path, account: &str, replace: Replace) -> Result<Enrolment> {
    let mut bytes = [0u8; SEED_BYTES];
    std::fs::File::open("/dev/urandom")
        .and_then(|mut source| source.read_exact(&mut bytes))
        .context("cannot read randomness for the authenticator seed")?;
    let secret = encode_base32(&bytes);
    let held = WRITES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    write(
        path,
        &Stored {
            secret: secret.clone(),
            last_step: None,
        },
        replace,
    )?;
    drop(held);
    ENROLLED.store(true, Ordering::Relaxed);
    let uri = uri(&secret, account);
    let svg = qrcode::QrCode::new(uri.as_bytes())
        .context("cannot draw the enrolment QR")?
        .render::<qrcode::render::svg::Color>()
        .min_dimensions(QR_MIN_PIXELS, QR_MIN_PIXELS)
        .build();
    Ok(Enrolment { uri, secret, svg })
}

fn write(path: &Path, stored: &Stored, replace: Replace) -> Result<()> {
    let parent = path.parent().context("seed path has no directory")?;
    std::fs::create_dir_all(parent).context("cannot create the secrets directory")?;
    let mut temporary =
        tempfile::NamedTempFile::new_in(parent).context("cannot create a seed temp file")?;
    let bytes = serde_json::to_vec(stored).context("cannot encode the seed")?;
    temporary
        .write_all(&bytes)
        .context("cannot write the seed")?;
    temporary
        .as_file()
        .sync_all()
        .context("cannot flush the seed")?;
    match replace {
        Replace::Always => temporary
            .persist(path)
            .map(drop)
            .map_err(|_| anyhow::anyhow!("cannot replace the seed")),
        Replace::Never => temporary
            .persist_noclobber(path)
            .map(drop)
            .map_err(|_| anyhow::anyhow!(ALREADY_ENROLLED)),
    }
}

#[cfg(test)]
#[path = "../../../tests/telegram/inbound/seed.rs"]
mod tests;
