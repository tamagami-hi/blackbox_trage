mod config;
mod engine;
mod fetch;
mod reply;
mod session;
mod types;

use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use anyhow::{Result, bail};
use tokio::time::Instant;

pub(crate) use config::{Seeded, Service};
pub(crate) use engine::credentials as get_credentials;
use reply::Reply;
pub(crate) use types::DhanCredentials;
use types::DhanSession;

use crate::market::clock;
use crate::server::state::{EngineState, TokenRequest};

pub(crate) const KILLED_NO_TOKEN: &str =
    "the kill switch is engaged, so no token is fetched; lift it to fetch one";

pub(crate) const REFRESH_MARGIN_SECONDS: i64 = 300;
const NO_TOKEN_PATIENCE: Duration = Duration::from_secs(30 * 60);
const SHORTEST_PATIENCE: Duration = Duration::from_secs(60);
const CODE_USED_RETRIES: u32 = 3;

static STOPPED: Mutex<Option<String>> = Mutex::new(None);

pub(crate) fn cache_path() -> PathBuf {
    crate::config::data_path("data/sessions/broker_dhan.json")
}

pub(crate) fn stopped() -> Option<String> {
    STOPPED
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
}

pub(crate) fn clear_stop() {
    *STOPPED.lock().unwrap_or_else(PoisonError::into_inner) = None;
}

fn stop(detail: &str) {
    *STOPPED.lock().unwrap_or_else(PoisonError::into_inner) = Some(detail.to_owned());
}

pub(crate) fn usable(session: &DhanSession, now: i64) -> bool {
    session.expires_at - now > REFRESH_MARGIN_SECONDS
}

pub(crate) fn load(path: &Path, client_id: &str, now: i64) -> Option<DhanSession> {
    session::load(path, client_id, now)
        .ok()
        .flatten()
        .filter(|session| usable(session, now))
}

pub(crate) async fn cached() -> Option<(DhanCredentials, i64, i64)> {
    let client_id = Seeded::from_env().ok()?.client_id;
    let now = clock::now_seconds();
    let path = cache_path();
    let session = tokio::task::spawn_blocking(move || load(&path, &client_id, now))
        .await
        .ok()??;
    let (obtained_at, expires_at) = (session.obtained_at, session.expires_at);
    Some((session.into(), obtained_at, expires_at))
}

pub(crate) struct Fetcher<'held> {
    pub(crate) client: reqwest::Client,
    pub(crate) service: &'held Service,
    pub(crate) account: &'held Seeded,
    pub(crate) store: PathBuf,
    pub(crate) patience: Duration,
}

pub(crate) fn patience_at(unix_seconds: i64) -> Duration {
    let until_download = crate::market::session::seconds_until_universe_phase(unix_seconds);
    if until_download > 0 {
        Duration::from_secs(until_download.unsigned_abs())
            .clamp(SHORTEST_PATIENCE, NO_TOKEN_PATIENCE)
    } else {
        NO_TOKEN_PATIENCE
    }
}

impl Fetcher<'_> {
    pub(crate) async fn fetch(
        &self,
        report: &(dyn Fn(String) + Sync),
        killed: &(dyn Fn() -> bool + Sync),
    ) -> Result<DhanSession> {
        if let Some(reason) = stopped() {
            bail!(
                "{reason}; the token fetch stays stopped until a fetch is requested from the console"
            );
        }
        let began = Instant::now();
        let mut used = 0u32;
        loop {
            if killed() {
                bail!("{KILLED_NO_TOKEN}");
            }
            let reply = fetch::fetch_once(
                &self.client,
                self.service,
                self.account,
                clock::now_seconds(),
            )
            .await;
            let wait = match reply {
                Reply::Token(fetched) => {
                    let session = DhanSession {
                        client_id: fetched.client_id,
                        access_token: fetched.access_token,
                        expires_at: fetched.expires_at,
                        obtained_at: fetched.obtained_at,
                    };
                    session::store(self.store.clone(), &session).await?;
                    return Ok(session);
                }
                Reply::Stop(detail) => {
                    stop(&detail);
                    bail!("{detail}");
                }
                Reply::Unavailable(detail) => bail!("{detail}"),
                Reply::CodeUsed(wait) => {
                    used += 1;
                    if used > CODE_USED_RETRIES {
                        bail!(
                            "the broker login service refused {used} codes in a row as already used"
                        );
                    }
                    wait
                }
                Reply::NoTokenYet(wait) => {
                    report(format!(
                        "the broker login service has no token for today yet; asking again in {}",
                        clock::describe(wait.as_secs() as i64)
                    ));
                    wait
                }
                Reply::Throttled(wait, why) => {
                    report(format!(
                        "the broker login service answered {why}; asking again in {}",
                        clock::describe(wait.as_secs() as i64)
                    ));
                    wait
                }
            };
            if began.elapsed() + wait > self.patience {
                bail!(
                    "no token from the broker login service after {}: its morning login has not \
                     run or failed, so the instrument download and every universe wait for it",
                    clock::describe(self.patience.as_secs() as i64)
                );
            }
            tokio::time::sleep(wait).await;
        }
    }
}

pub(crate) async fn fetch(
    report: &(dyn Fn(String) + Sync),
    killed: &(dyn Fn() -> bool + Sync),
) -> Result<DhanSession> {
    let service = Service::from_env()?;
    let account = Seeded::from_env()?;
    Fetcher {
        client: fetch::client(true)?,
        service: &service,
        account: &account,
        store: cache_path(),
        patience: patience_at(clock::now_seconds()),
    }
    .fetch(report, killed)
    .await
}

pub(crate) fn configuration_problems() -> Vec<String> {
    config::problems(&config::env_lookup)
}

pub(crate) async fn cached_credentials() -> Option<DhanCredentials> {
    cached().await.map(|(credentials, _, _)| credentials)
}

struct Shown<'held>(&'held EngineState);

impl Drop for Shown<'_> {
    fn drop(&mut self) {
        self.0.token_wait(None);
    }
}

pub(crate) async fn waited(
    engine: &EngineState,
    remaining: String,
    wait: Duration,
) -> Option<TokenRequest> {
    engine.token_wait(Some(remaining));
    let _shown = Shown(engine);
    tokio::select! {
        () = tokio::time::sleep(wait) => None,
        () = engine.wait_for_token_request() => engine.take_token_request(),
    }
}

#[cfg(test)]
#[path = "../../../tests/dhan/token/mod.rs"]
mod tests;
