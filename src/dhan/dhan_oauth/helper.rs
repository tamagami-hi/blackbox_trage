use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{PoisonError, RwLock};

use anyhow::{Result, bail};
use tokio::time::Duration;

use super::server_callbacks::{AUTH_BASE, exchange_token, generate_consent};
use super::types::{Account, Config, DhanCredentials, DhanSession};
use super::{KILLED_NO_LOGIN, LOGIN_TURN, browser, callback, session};
use crate::control::Switch;
use crate::dhan::pacing::Pacer;
use crate::market::{clock, session as market};
use crate::server::state::EngineState;
use crate::server::state::helper::{HelperState, HelperView};
use crate::telegram::{Notice, Topic};

const MAX_ATTEMPTS: u32 = 5;
const RETRY_GAP: Duration = Duration::from_secs(20);
const TRADING_WAIT: Duration = Duration::from_secs(5);
const TRADING_FIRST_SECONDS: i64 = 600;

#[derive(Clone)]
struct Held {
    credentials: DhanCredentials,
    obtained_at: i64,
    expires_at: i64,
}

static HELD: RwLock<Option<Held>> = RwLock::new(None);
static REFUSED: AtomicBool = AtomicBool::new(false);
static REFUSAL: tokio::sync::Notify = tokio::sync::Notify::const_new();

pub(crate) fn configured() -> bool {
    !super::broker::AuthMode::current().is_ok_and(super::broker::AuthMode::is_broker)
        && Config::of(Account::Helper).is_ok()
}

pub(crate) fn credentials() -> Option<DhanCredentials> {
    if REFUSED.load(Ordering::Relaxed) {
        return None;
    }
    let held = HELD.read().unwrap_or_else(PoisonError::into_inner);
    held.as_ref()
        .filter(|held| held.expires_at > clock::now_seconds())
        .map(|held| held.credentials.clone())
}

pub(crate) fn refused(detail: &str) {
    if REFUSED.swap(true, Ordering::Relaxed) {
        return;
    }
    eprintln!("Dhan refused a call from the helper account: {detail}");
    REFUSAL.notify_one();
    Notice::problem(Topic::Login, "Dhan refused the helper account")
        .error(detail.to_owned())
        .next(
            "the trading account carries every call; check the helper's Data API subscription, \
             then log the helper in again from the console",
        )
        .send();
}

fn hold(session: &DhanSession) {
    let held = Held {
        credentials: DhanCredentials {
            client_id: session.client_id.clone(),
            access_token: session.access_token.clone(),
        },
        obtained_at: session.obtained_at,
        expires_at: session.expires_at,
    };
    *HELD.write().unwrap_or_else(PoisonError::into_inner) = Some(held);
    REFUSED.store(false, Ordering::Relaxed);
}

fn held_today() -> Option<Held> {
    let now = clock::now_seconds();
    HELD.read()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
        .filter(|held| held.expires_at > now)
        .filter(|held| clock::ist_day_number(held.obtained_at) == clock::ist_day_number(now))
}

fn view(state: HelperState, detail: String, attempts_today: u32) -> HelperView {
    let held = HELD.read().unwrap_or_else(PoisonError::into_inner).clone();
    HelperView {
        configured: true,
        state,
        detail,
        client_id: held.as_ref().map(|held| held.credentials.client_id.clone()),
        expires_at_ms: held.map(|held| held.expires_at * 1_000),
        attempts_today,
    }
}

async fn load_cached() {
    let Ok(config) = Config::of(Account::Helper) else {
        return;
    };
    let path = session::path_of(Account::Helper);
    let now = clock::now_seconds();
    let loaded = tokio::task::spawn_blocking(move || session::load(&path, &config, now)).await;
    if let Ok(Ok(Some(saved))) = loaded {
        hold(&saved);
    }
}

async fn log_in(pacer: &Pacer) -> Result<DhanSession> {
    let config = Config::of(Account::Helper)?;
    if !browser::is_configured_for(Account::Helper) {
        bail!(
            "the helper logs in only through the sidecar: DHAN_BROWSER_URL, {} and {} must be set",
            Account::Helper.variable("ACCOUNT_ID"),
            Account::Helper.variable("ACCOUNT_PIN")
        );
    }
    let Some(endpoint) = browser::endpoint() else {
        bail!("DHAN_BROWSER_URL is not set, so there is no sidecar");
    };
    let _turn = LOGIN_TURN.lock().await;
    let redirect = callback::redirect_url()?;
    let (_gate, _candidates) = callback::begin(redirect.clone());
    let consent = generate_consent(&config, AUTH_BASE, pacer).await?;
    let token_id =
        browser::drive(&endpoint, (&consent, redirect.as_str()), Account::Helper).await?;
    let saved = exchange_token(&config, &token_id, AUTH_BASE, pacer).await?;
    session::store(session::path_of(Account::Helper), &saved).await?;
    Ok(saved)
}

fn killed(engine: &EngineState) -> bool {
    engine.switch_value(Switch::Kill)
}

async fn until_lifted(engine: &EngineState) {
    let mut authority = engine.authority();
    let _lifted = authority.wait_for(|held| !held.killed).await;
}

enum Window {
    LoggedIn,
    Failed,
    Killed,
}

async fn attempt(engine: &EngineState, pacer: &Pacer, attempts: &mut u32) -> bool {
    if killed(engine) {
        return false;
    }
    *attempts += 1;
    engine.helper_changed(view(
        HelperState::LoggingIn,
        format!("logging in, attempt {attempts}"),
        *attempts,
    ));
    match log_in(pacer).await {
        Ok(saved) => {
            hold(&saved);
            let left = clock::describe(saved.expires_at - clock::now_seconds());
            engine.helper_changed(view(
                HelperState::Ready,
                format!("logged in; quotes and Margin Sense share both accounts' windows; token valid for {left}"),
                *attempts,
            ));
            Notice::info(Topic::Login, "the helper account is logged in")
                .fact("token valid for", left)
                .send();
            true
        }
        Err(error) => {
            let detail = format!("{error:#}");
            eprintln!("Helper login failed: {detail}");
            engine.helper_changed(view(
                HelperState::Failed,
                format!("login attempt {attempts} failed: {detail}"),
                *attempts,
            ));
            false
        }
    }
}

async fn trading_logged_in_today() -> bool {
    let now = clock::now_seconds();
    super::saved_credentials()
        .await
        .is_some_and(|(_, obtained_at, _)| {
            clock::ist_day_number(obtained_at) == clock::ist_day_number(now)
        })
}

async fn wait_or_request(engine: &EngineState, wait: Duration) -> bool {
    tokio::select! {
        () = tokio::time::sleep(wait) => false,
        () = engine.wait_for_helper_login() => true,
        () = REFUSAL.notified() => {
            engine.helper_changed(view(
                HelperState::Refused,
                "Dhan refused a call from the helper account, so every call goes from the \
                 trading account until the helper logs in again"
                    .to_owned(),
                0,
            ));
            false
        }
    }
}

async fn in_window(engine: &EngineState, pacer: &Pacer, attempts: &mut u32) -> Window {
    while !trading_logged_in_today().await
        && market::seconds_left_in_login_window(clock::now_seconds()) > TRADING_FIRST_SECONDS
    {
        if killed(engine) {
            return Window::Killed;
        }
        engine.helper_changed(view(
            HelperState::Waiting,
            "waiting for the trading account's login, which goes first".to_owned(),
            *attempts,
        ));
        if wait_or_request(engine, TRADING_WAIT).await {
            break;
        }
    }
    while *attempts < MAX_ATTEMPTS {
        if killed(engine) {
            return Window::Killed;
        }
        if attempt(engine, pacer, attempts).await {
            return Window::LoggedIn;
        }
        let left = market::seconds_left_in_login_window(clock::now_seconds());
        if left <= 0 {
            break;
        }
        wait_or_request(engine, RETRY_GAP.min(clock::wait_of(left))).await;
    }
    Window::Failed
}

pub(crate) async fn run(engine: EngineState, pacer: Pacer) {
    if super::broker::AuthMode::current().is_ok_and(super::broker::AuthMode::is_broker) {
        engine.helper_changed(HelperView {
            detail: "not used: DHAN_AUTH_MODE=broker_login runs on the trading account alone, \
                     which carries every call"
                .to_owned(),
            ..HelperView::default()
        });
        return;
    }
    if !configured() {
        engine.helper_changed(HelperView {
            detail: format!(
                "not configured: set {}, {}, {}, {}, {} and {} to share the quote and Margin \
                 Sense calls with a second account",
                Account::Helper.variable("CLIENT_ID"),
                Account::Helper.variable("API_KEY"),
                Account::Helper.variable("API_SECRET"),
                Account::Helper.variable("ACCOUNT_ID"),
                Account::Helper.variable("TOTP_SECRET"),
                Account::Helper.variable("ACCOUNT_PIN")
            ),
            ..HelperView::default()
        });
        return;
    }
    load_cached().await;
    let mut attempts = 0u32;
    let mut day = clock::ist_day_number(clock::now_seconds());
    loop {
        if killed(&engine) {
            engine.helper_changed(view(
                HelperState::Waiting,
                KILLED_NO_LOGIN.to_owned(),
                attempts,
            ));
            until_lifted(&engine).await;
            continue;
        }
        let now = clock::now_seconds();
        if clock::ist_day_number(now) != day {
            day = clock::ist_day_number(now);
            attempts = 0;
        }
        if let Some(held) = held_today() {
            if !REFUSED.load(Ordering::Relaxed) {
                engine.helper_changed(view(
                    HelperState::Ready,
                    format!(
                        "logged in; quotes and Margin Sense share both accounts' windows; \
                         token valid for {}",
                        clock::describe(held.expires_at - now)
                    ),
                    attempts,
                ));
            }
            let until_window = market::seconds_until_login_open(now);
            let until_expiry = held.expires_at - now;
            if wait_or_request(&engine, clock::wait_of(until_window.min(until_expiry))).await {
                attempt(&engine, &pacer, &mut attempts).await;
            }
            continue;
        }
        if market::login_window_open(now) && attempts < MAX_ATTEMPTS {
            match in_window(&engine, &pacer, &mut attempts).await {
                Window::LoggedIn | Window::Killed => continue,
                Window::Failed => {
                    Notice::problem(Topic::Login, "the helper account did not log in today")
                        .fact("attempts", format!("{attempts} of {MAX_ATTEMPTS}"))
                        .next(
                            "the trading account carries every call; log the helper in from \
                             the console",
                        )
                        .send();
                }
            }
        }
        let wait = market::seconds_until_login_open(clock::now_seconds());
        let state = if attempts > 0 {
            HelperState::Failed
        } else {
            HelperState::Waiting
        };
        engine.helper_changed(view(
            state,
            format!(
                "no helper session for today; the next login window ({}) is {} away, or log in \
                 from the console",
                market::LOGIN_LABEL,
                clock::describe(wait)
            ),
            attempts,
        ));
        if wait_or_request(&engine, clock::wait_of(wait)).await {
            attempt(&engine, &pacer, &mut attempts).await;
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/dhan/dhan_oauth/helper.rs"]
mod tests;
