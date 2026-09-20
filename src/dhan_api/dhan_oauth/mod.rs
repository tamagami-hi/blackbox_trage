mod browser;
pub(crate) mod callback;
mod server_callbacks;
mod session;
pub(crate) mod totp;
mod types;

#[cfg(test)]
#[path = "../../../tests/dhan_api/dhan_oauth/flow_tests.rs"]
mod flow_tests;

use anyhow::{Result, bail};
use server_callbacks::{AUTH_BASE, exchange_token, generate_consent};
use tokio::time::{Duration, Instant, timeout_at};
use types::{Config, DhanSession};

pub(crate) use browser::is_configured as browser_configured;
pub(crate) use types::DhanCredentials;

use crate::control::Switch;
use crate::market::{clock, session as market};
use crate::metrics::limits::{self, CONSENTS_PER_DAY};
use crate::pipeline::Stage;
use crate::server::state::{EngineState, EventKind, LoginDrive, Phase};

const LOGIN_TIMEOUT: Duration = Duration::from_secs(300);
const AUTOMATED_TIMEOUT: Duration = Duration::from_secs(200);
const RETRY_GAP: Duration = Duration::from_secs(20);
const MAX_WINDOW_ATTEMPTS: u32 = 5;

async fn saved_credentials() -> Option<DhanCredentials> {
    let config = Config::from_env().ok()?;
    let now = time::OffsetDateTime::now_utc().unix_timestamp();
    let path = session::path();
    let session = tokio::task::spawn_blocking(move || session::load(&path, &config, now))
        .await
        .ok()?
        .ok()??;
    let remaining = session.expires_at - now;
    println!(
        "Reusing the saved Dhan session, {} minutes left.",
        remaining / 60
    );
    Some(session.into())
}

pub(crate) async fn get_credentials(
    engine: &EngineState,
    forced: Option<LoginDrive>,
) -> Result<DhanCredentials> {
    if let Some(drive) = forced {
        return Ok(login(engine, drive).await?.into());
    }
    if let Some(existing) = saved_credentials().await {
        engine.stage_blocked(Stage::AutoLogin, "not needed; a saved session was reused");
        engine.stage_done(Stage::Authenticate, "reused the saved session");
        engine.stage_done(Stage::TokenCache, "session file still valid");
        return Ok(existing);
    }
    Ok(scheduled_login(engine).await?.into())
}

pub(crate) async fn login(engine: &EngineState, drive: LoginDrive) -> Result<DhanSession> {
    let config = Config::from_env()?;
    engine.login_requested();
    match interactive_login(&config, engine, drive).await {
        Ok(session) => {
            engine.login_succeeded();
            println!("Dhan login complete. The session has been saved.");
            crate::telegram::notify(
                crate::telegram::Severity::Info,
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
    let mut exhausted_day: Option<i64> = None;

    loop {
        let now = clock::now_seconds();
        let today = clock::ist_day_number(now);
        let spent = exhausted_day == Some(today);

        if spent || !market::login_window_open(now) {
            let wait = market::seconds_until_login_open(now);
            let remaining = clock::describe(wait);
            if !spent {
                engine.set_phase(
                    Phase::Authenticating,
                    format!(
                        "no saved session; the next automatic login window is {} away ({})",
                        remaining,
                        market::LOGIN_LABEL
                    ),
                );
            }
            engine.login_window_wait(Some(remaining));
            let requested = wait_or_request(engine, Duration::from_secs(wait as u64)).await;
            engine.login_window_wait(None);
            if let Some(drive) = requested {
                return login(engine, drive).await;
            }
            continue;
        }

        let mut attempt = 0u32;
        let mut last_error = String::new();

        while attempt < MAX_WINDOW_ATTEMPTS && market::login_window_open(clock::now_seconds()) {
            attempt += 1;
            match login(engine, LoginDrive::Scheduled).await {
                Ok(session) => return Ok(session),
                Err(error) => last_error = format!("{error:#}"),
            }

            let left = market::seconds_left_in_login_window(clock::now_seconds());
            if attempt >= MAX_WINDOW_ATTEMPTS || left <= 0 {
                break;
            }
            engine.note(
                EventKind::Login,
                format!(
                    "automatic login {attempt} of {MAX_WINDOW_ATTEMPTS} failed; {} left in the {} window",
                    clock::describe(left),
                    market::LOGIN_LABEL
                ),
            );
            if let Some(drive) =
                wait_or_request(engine, RETRY_GAP.min(Duration::from_secs(left as u64))).await
            {
                return login(engine, drive).await;
            }
        }

        exhausted_day = Some(today);
        let next = clock::describe(market::seconds_until_login_open(clock::now_seconds()));
        let detail = format!(
            "{attempt} automatic logins failed, the daily budget of {MAX_WINDOW_ATTEMPTS}; \
             next window in {next}. Last error: {last_error}"
        );
        engine.set_phase(Phase::AuthFailed, detail.clone());
        crate::telegram::notify(
            crate::telegram::Severity::Problem,
            format!(
                "Dhan login failed {attempt} times and the automatic budget for today is spent. \
                 The engine has no access token and will not retry until the {} window in {next}. \
                 Last error: {last_error}",
                market::LOGIN_LABEL
            ),
        );
    }
}

async fn wait_or_request(engine: &EngineState, wait: Duration) -> Option<LoginDrive> {
    tokio::select! {
        () = tokio::time::sleep(wait) => None,
        () = engine.wait_for_login_request() => engine.take_login_request(),
    }
}

async fn interactive_login(
    config: &Config,
    engine: &EngineState,
    drive: LoginDrive,
) -> Result<DhanSession> {
    let redirect = callback::redirect_url()?;
    let (_gate, mut candidates) = callback::begin(redirect.clone());

    engine.stage_begin(Stage::Authenticate);
    if limits::exhausted(engine.consents_used(), CONSENTS_PER_DAY) {
        let detail = format!(
            "Dhan's cap of {CONSENTS_PER_DAY} consent generations for today is spent; \
             not sending another"
        );
        engine.stage_failed(Stage::Authenticate, detail.clone());
        bail!(detail);
    }
    engine.record_consent();
    let login_url = match generate_consent(config, AUTH_BASE).await {
        Ok(url) => url,
        Err(error) => {
            engine.stage_failed(Stage::Authenticate, format!("{error:#}"));
            return Err(error);
        }
    };
    engine.login_consent(&login_url);
    println!("Open this Dhan login URL in your browser:\n{login_url}");
    println!("Callback will arrive at {redirect}");

    let automation = match drive {
        LoginDrive::Manual => None,
        LoginDrive::Automated => browser::endpoint(),
        LoginDrive::Scheduled if engine.switch_value(Switch::BrokerAutomatedLogin) => {
            browser::endpoint()
        }
        LoginDrive::Scheduled => None,
    };
    let deadline = Instant::now()
        + if automation.is_some() {
            AUTOMATED_TIMEOUT
        } else {
            LOGIN_TIMEOUT
        };

    match automation {
        Some(endpoint) => {
            engine.stage_begin(Stage::AutoLogin);
            engine.note(
                EventKind::Login,
                if drive == LoginDrive::Automated {
                    "the browser sidecar is driving the consent page, forced from the console"
                } else {
                    "the browser sidecar is driving the consent page"
                },
            );
            match browser::drive(&endpoint, &login_url, redirect.as_str()).await {
                Ok(token_id) => {
                    engine.stage_done(Stage::AutoLogin, "the sidecar returned a tokenId");
                    engine.record_rest_call();
                    match exchange_token(config, &token_id, AUTH_BASE).await {
                        Ok(session) => {
                            engine.stage_done(Stage::Authenticate, "token exchanged");
                            session::store(session::path(), &session).await?;
                            engine.stage_done(Stage::TokenCache, "session file written");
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
                    engine.stage_failed(Stage::AutoLogin, format!("{error:#}"));
                }
            }
        }
        None => engine.stage_blocked(
            Stage::AutoLogin,
            match drive {
                LoginDrive::Manual => {
                    "a manual login was requested, so the sidecar was skipped deliberately"
                }
                LoginDrive::Automated => {
                    "automation was forced but DHAN_BROWSER_URL is not set, so there is no \
                     sidecar to call"
                }
                LoginDrive::Scheduled if browser::endpoint().is_some() => {
                    "the broker automated login switch is off"
                }
                LoginDrive::Scheduled => "automation is off; DHAN_BROWSER_URL is not set",
            },
        ),
    }

    let mut rejected = 0u32;

    loop {
        let candidate = timeout_at(deadline, candidates.recv())
            .await
            .map_err(|_| anyhow::anyhow!("Dhan browser login timed out"))?;
        let Some(token_id) = candidate else {
            bail!("Dhan callback channel closed before login completed");
        };

        engine.record_rest_call();
        match exchange_token(config, &token_id, AUTH_BASE).await {
            Ok(session) => {
                engine.stage_done(Stage::Authenticate, "token exchanged");
                session::store(session::path(), &session).await?;
                engine.stage_done(Stage::TokenCache, "session file written");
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
