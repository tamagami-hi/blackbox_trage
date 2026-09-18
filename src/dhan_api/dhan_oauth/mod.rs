mod browser;
pub(crate) mod callback;
mod server_callbacks;
mod session;
pub(crate) mod totp;
mod types;
pub(crate) mod window;

#[cfg(test)]
#[path = "../../../tests/dhan_api/dhan_oauth/flow_tests.rs"]
mod flow_tests;

use anyhow::{Result, bail};
use server_callbacks::{AUTH_BASE, exchange_token, generate_consent};
use tokio::time::{Duration, Instant, timeout_at};
use types::{Config, DhanSession};

pub(crate) use browser::is_configured as browser_configured;
pub(crate) use types::DhanCredentials;

use crate::server::state::{EngineState, EventKind, Phase};

const LOGIN_TIMEOUT: Duration = Duration::from_secs(300);
const AUTOMATED_TIMEOUT: Duration = Duration::from_secs(200);
const RETRY_GAP: Duration = Duration::from_secs(20);

pub(crate) fn saved_credentials() -> Option<DhanCredentials> {
    let config = Config::from_env().ok()?;
    let now = time::OffsetDateTime::now_utc().unix_timestamp();
    let session = session::load(&session::path(), &config, now).ok()??;
    let remaining = session.expires_at - now;
    println!(
        "Reusing the saved Dhan session, {} minutes left.",
        remaining / 60
    );
    Some(session.into())
}

pub(crate) async fn get_credentials(engine: &EngineState, forced: bool) -> Result<DhanCredentials> {
    if forced {
        return Ok(login(engine).await?.into());
    }
    if let Some(existing) = saved_credentials() {
        return Ok(existing);
    }
    Ok(scheduled_login(engine).await?.into())
}

pub(crate) async fn login(engine: &EngineState) -> Result<DhanSession> {
    let config = Config::from_env()?;
    engine.login_requested();
    match interactive_login(&config, engine).await {
        Ok(session) => {
            engine.login_succeeded();
            println!("Dhan login complete. The session has been saved.");
            crate::notify::notify(
                crate::notify::Severity::Info,
                "Dhan login complete; the engine has a fresh access token",
            );
            Ok(session)
        }
        Err(error) => {
            engine.login_failed(format!("{error:#}"));
            Err(error)
        }
    }
}

async fn scheduled_login(engine: &EngineState) -> Result<DhanSession> {
    loop {
        let now = window::now_seconds();

        if !window::is_open(now) {
            let wait = window::seconds_until_open(now);
            let remaining = window::describe(wait);
            engine.set_phase(
                Phase::Authenticating,
                format!(
                    "no saved session; the next automatic login window is {} away ({})",
                    remaining,
                    window::LABEL
                ),
            );
            engine.login_window_wait(Some(remaining));
            let requested = wait_or_request(engine, Duration::from_secs(wait as u64)).await;
            engine.login_window_wait(None);
            if requested {
                return login(engine).await;
            }
            continue;
        }

        match login(engine).await {
            Ok(session) => return Ok(session),
            Err(error) => {
                let left = window::seconds_left(window::now_seconds());
                if left <= 0 {
                    return Err(error);
                }
                let gap = RETRY_GAP.min(Duration::from_secs(left as u64));
                engine.note(
                    EventKind::Login,
                    format!(
                        "retrying the automatic login; {} left in the {} window",
                        window::describe(left),
                        window::LABEL
                    ),
                );
                if wait_or_request(engine, gap).await {
                    return login(engine).await;
                }
            }
        }
    }
}

async fn wait_or_request(engine: &EngineState, wait: Duration) -> bool {
    tokio::select! {
        () = tokio::time::sleep(wait) => false,
        () = engine.wait_for_login_request() => {
            engine.take_login_request();
            true
        }
    }
}

async fn interactive_login(config: &Config, engine: &EngineState) -> Result<DhanSession> {
    let redirect = callback::redirect_url()?;
    let (_gate, mut candidates) = callback::begin(redirect.clone());

    let login_url = generate_consent(config, AUTH_BASE).await?;
    engine.login_consent(&login_url);
    println!("Open this Dhan login URL in your browser:\n{login_url}");
    println!("Callback will arrive at {redirect}");

    let automation = browser::endpoint();
    let deadline = Instant::now()
        + if automation.is_some() {
            AUTOMATED_TIMEOUT
        } else {
            LOGIN_TIMEOUT
        };

    if let Some(endpoint) = automation {
        engine.note(
            EventKind::Login,
            "the browser sidecar is driving the consent page",
        );
        match browser::drive(&endpoint, &login_url, redirect.as_str()).await {
            Ok(token_id) => {
                engine.note(EventKind::Login, "the browser sidecar returned a tokenId");
                match exchange_token(config, &token_id, AUTH_BASE).await {
                    Ok(session) => {
                        session::save(&session::path(), &session)?;
                        return Ok(session);
                    }
                    Err(error) => {
                        eprintln!("Discarded the sidecar tokenId: {error:#}");
                        engine.note(
                            EventKind::Problem,
                            format!("the sidecar tokenId was rejected: {error:#}"),
                        );
                    }
                }
            }
            Err(error) => {
                eprintln!("Browser login failed: {error:#}");
                engine.note(EventKind::Problem, format!("{error:#}"));
            }
        }
    }

    let mut rejected = 0u32;

    loop {
        let candidate = timeout_at(deadline, candidates.recv())
            .await
            .map_err(|_| anyhow::anyhow!("Dhan browser login timed out"))?;
        let Some(token_id) = candidate else {
            bail!("Dhan callback channel closed before login completed");
        };

        match exchange_token(config, &token_id, AUTH_BASE).await {
            Ok(session) => {
                session::save(&session::path(), &session)?;
                return Ok(session);
            }
            Err(error) => {
                rejected += 1;
                eprintln!("Discarded a Dhan callback: {error:#}");
                if rejected >= 5 {
                    bail!("Five Dhan callbacks were rejected; the last said: {error:#}");
                }
            }
        }
    }
}
