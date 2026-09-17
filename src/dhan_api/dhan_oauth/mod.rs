pub(crate) mod callback;
mod server_callbacks;
pub(crate) mod totp;
mod session;
mod types;

#[cfg(test)]
#[path = "../../../tests/dhan_api/dhan_oauth/flow_tests.rs"]
mod flow_tests;

use anyhow::{Result, bail};
use server_callbacks::{AUTH_BASE, exchange_token, generate_consent};
use tokio::time::{Duration, Instant, timeout_at};
use types::{Config, DhanSession};

pub(crate) use types::DhanCredentials;

use crate::server::state::EngineState;

const LOGIN_TIMEOUT: Duration = Duration::from_secs(300);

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

pub(crate) async fn get_credentials(engine: &EngineState) -> Result<DhanCredentials> {
    if let Some(existing) = saved_credentials() {
        return Ok(existing);
    }
    Ok(login(engine).await?.into())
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

async fn interactive_login(config: &Config, engine: &EngineState) -> Result<DhanSession> {
    let redirect = callback::redirect_url()?;
    let (_gate, mut candidates) = callback::begin(redirect.clone());

    let login_url = generate_consent(config, AUTH_BASE).await?;
    engine.login_consent(&login_url);
    println!("Open this Dhan login URL in your browser:\n{login_url}");
    println!("Callback will arrive at {redirect}");

    let deadline = Instant::now() + LOGIN_TIMEOUT;
    let mut rejected = 0u32;

    loop {
        let candidate = timeout_at(deadline, candidates.recv())
            .await
            .map_err(|_| anyhow::anyhow!("Dhan browser login timed out after five minutes"))?;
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
