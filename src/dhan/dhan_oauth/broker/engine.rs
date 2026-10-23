use anyhow::{Result, bail};

use super::super::types::DhanCredentials;
use super::super::{KILLED_NO_LOGIN, waited};
use super::{cached, clear_stop, fetch};
use crate::control::Switch;
use crate::market::{clock, session as market};
use crate::pipeline::Stage;
use crate::server::state::{CachedSession, EngineState, EventKind, LoginDrive, Phase};
use crate::telegram::{Notice, Topic};

pub(crate) const NOT_USED: &str =
    "not used: DHAN_AUTH_MODE=broker_login fetches the token from the broker login service";

fn today(obtained_at: i64, now: i64) -> bool {
    obtained_at > 0 && clock::ist_day_number(obtained_at) == clock::ist_day_number(now)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Plan {
    Reuse,
    WaitThenFetch(i64),
    Fetch,
}

pub(crate) fn plan(held_obtained_at: Option<i64>, now: i64) -> Plan {
    if held_obtained_at.is_some_and(|obtained_at| today(obtained_at, now)) {
        return Plan::Reuse;
    }
    match market::seconds_until_login_window_closes(now) {
        0 => Plan::Fetch,
        wait => Plan::WaitThenFetch(wait),
    }
}

fn reused(
    engine: &EngineState,
    credentials: DhanCredentials,
    expires_at: i64,
    how: &str,
) -> DhanCredentials {
    let remaining = clock::describe(expires_at - clock::now_seconds());
    engine.stage_done(
        Stage::Authenticate,
        format!("{how} from the broker login service"),
    );
    engine.stage_done(Stage::TokenCache, format!("valid for another {remaining}"));
    println!("Using the token {how} from the broker login service, {remaining} left.");
    credentials
}

async fn fetched(engine: &EngineState) -> Result<DhanCredentials> {
    let started = "fetching the access token from the broker login service";
    engine.set_phase(Phase::Authenticating, started);
    engine.stage_begin(Stage::Authenticate);
    let report = |detail: String| {
        engine.set_phase(Phase::Authenticating, detail.clone());
        engine.stage_progress(Stage::Authenticate, detail);
    };
    let killed = || engine.switch_value(Switch::Kill);
    match fetch(&report, &killed).await {
        Ok(session) => {
            engine.login_succeeded();
            let expires_at = session.expires_at;
            let left = clock::describe(expires_at - clock::now_seconds());
            engine.note(
                EventKind::Login,
                format!("fetched the access token from the broker login service, valid for {left}"),
            );
            Notice::info(
                Topic::Login,
                "fetched the Dhan token from the broker login service",
            )
            .fact("token valid for", left)
            .send();
            Ok(reused(engine, session.into(), expires_at, "fetched"))
        }
        Err(error) => {
            let detail = format!("{error:#}");
            engine.login_failed(detail.clone());
            engine.stage_failed(Stage::Authenticate, detail);
            Err(error)
        }
    }
}

pub(crate) async fn credentials(
    engine: &EngineState,
    forced: Option<LoginDrive>,
) -> Result<DhanCredentials> {
    if engine.switch_value(Switch::Kill) {
        bail!("{KILLED_NO_LOGIN}");
    }
    let held = cached().await;
    let now = clock::now_seconds();
    engine.login_cached(
        held.as_ref()
            .map(|(_, obtained_at, expires_at)| CachedSession {
                obtained_today: today(*obtained_at, now),
                valid_for: clock::describe(expires_at - now),
                expires_at_ms: expires_at * 1_000,
            }),
    );
    engine.stage_blocked(Stage::AutoLogin, NOT_USED);
    match forced {
        Some(LoginDrive::Cached) => {
            let Some((credentials, _, expires_at)) = held else {
                let detail = "no cached token from the broker login service is on disk, or it \
                              expires within five minutes";
                engine.stage_failed(Stage::Authenticate, detail);
                bail!(detail);
            };
            return Ok(reused(engine, credentials, expires_at, "cached"));
        }
        Some(_) => {
            clear_stop();
            return fetched(engine).await;
        }
        None => {}
    }
    let wait = match (
        plan(held.as_ref().map(|(_, obtained_at, _)| *obtained_at), now),
        held,
    ) {
        (Plan::Reuse, Some((credentials, _, expires_at))) => {
            return Ok(reused(engine, credentials, expires_at, "reused today"));
        }
        (Plan::WaitThenFetch(wait), _) => wait,
        _ => 0,
    };
    if wait > 0 {
        let remaining = clock::describe(wait);
        engine.set_phase(
            Phase::Authenticating,
            format!(
                "no token for today yet; the broker login service logs in by 08:30 IST, so the \
                 fetch waits {remaining}"
            ),
        );
        if let Some(drive) = waited(engine, remaining, clock::wait_of(wait)).await
            && drive != LoginDrive::Cached
        {
            clear_stop();
        }
    }
    fetched(engine).await
}

#[cfg(test)]
#[path = "../../../../tests/dhan/dhan_oauth/broker/engine.rs"]
mod tests;
