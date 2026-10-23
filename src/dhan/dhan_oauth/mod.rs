pub(crate) mod broker;
mod browser;
pub(crate) mod callback;
pub(crate) mod helper;
mod server_callbacks;
mod session;
pub(crate) mod totp;
mod types;

#[cfg(test)]
#[path = "../../../tests/dhan/dhan_oauth/flow_tests.rs"]
mod flow_tests;

use std::sync::atomic::{AtomicI64, Ordering};

use anyhow::{Result, bail};
use server_callbacks::{AUTH_BASE, exchange_token, generate_consent};
use tokio::time::{Duration, Instant, timeout_at};
use types::{Config, DhanSession};

pub(crate) use browser::is_configured as browser_configured;
pub(crate) use types::{Account, DhanCredentials};

use crate::control::Switch;
use crate::dhan::pacing::Pacer;
use crate::market::{calendar, clock, session as market};
use crate::metrics::limits::{self, CONSENTS_PER_DAY};
use crate::pipeline::Stage;
use crate::server::state::{CachedSession, EngineState, EventKind, LoginDrive, Phase};
use crate::telegram::{Notice, Topic};

pub(crate) const KILLED_NO_LOGIN: &str =
    "the kill switch is engaged, so neither account logs in; lift it to log in";
const LOGIN_TIMEOUT: Duration = Duration::from_secs(300);
const AUTOMATED_TIMEOUT: Duration = Duration::from_secs(200);
const RETRY_GAP: Duration = Duration::from_secs(20);
const MAX_WINDOW_ATTEMPTS: u32 = 5;

pub(super) static LOGIN_TURN: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
static CACHED_ANNOUNCED: AtomicI64 = AtomicI64::new(i64::MIN);
static ATTEMPT_ANNOUNCED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

async fn saved_credentials() -> Option<(DhanCredentials, i64, i64)> {
    if broker::AuthMode::current().is_ok_and(broker::AuthMode::is_broker) {
        return broker::cached().await;
    }
    let config = Config::from_env().ok()?;
    let now = time::OffsetDateTime::now_utc().unix_timestamp();
    let path = session::path();
    let session = tokio::task::spawn_blocking(move || session::load(&path, &config, now))
        .await
        .ok()?
        .ok()??;
    let obtained_at = session.obtained_at;
    let expires_at = session.expires_at;
    Some((session.into(), obtained_at, expires_at))
}

pub(crate) async fn cached_credentials() -> Option<DhanCredentials> {
    saved_credentials()
        .await
        .map(|(credentials, _, _)| credentials)
}

pub(crate) async fn get_credentials(
    engine: &EngineState,
    forced: Option<LoginDrive>,
    pacer: &Pacer,
) -> Result<DhanCredentials> {
    let mode = broker::AuthMode::current().inspect_err(|error| {
        engine.stage_failed(Stage::Authenticate, format!("{error:#}"));
    })?;
    if mode.is_broker() {
        return broker::engine::credentials(engine, forced).await;
    }
    let held = saved_credentials().await;
    let now = clock::now_seconds();
    engine.login_cached(
        held.as_ref()
            .map(|(_, obtained_at, expires_at)| CachedSession {
                obtained_today: *obtained_at > 0
                    && clock::ist_day_number(*obtained_at) == clock::ist_day_number(now),
                valid_for: clock::describe(expires_at - now),
                expires_at_ms: expires_at * 1_000,
            }),
    );

    if forced == Some(LoginDrive::Cached) {
        let Some((existing, obtained_at, expires_at)) = held else {
            let detail = "no cached Dhan session is on disk, or it has expired; a login is the \
                          only way forward";
            engine.stage_failed(Stage::Authenticate, detail);
            bail!(detail);
        };
        let remaining = clock::describe(expires_at - now);
        let minted = if obtained_at > 0 {
            clock::iso_date(clock::ist_day_number(obtained_at))
        } else {
            "an unrecorded day".to_owned()
        };
        let detail = format!("started from the cached session minted {minted}, {remaining} left");
        engine.stage_blocked(
            Stage::AutoLogin,
            "not needed; started from the cached session",
        );
        engine.stage_done(Stage::Authenticate, detail.clone());
        engine.stage_done(Stage::TokenCache, format!("valid for another {remaining}"));
        engine.note(EventKind::Login, detail.clone());
        println!("Starting from the cached Dhan session, {remaining} left.");
        if CACHED_ANNOUNCED.swap(clock::ist_day_number(now), Ordering::Relaxed)
            != clock::ist_day_number(now)
        {
            Notice::info(Topic::Login, "started from the cached Dhan session")
                .fact("minted", minted)
                .fact("valid for", remaining)
                .send();
        }
        return Ok(existing);
    }

    if let Some(drive) = forced {
        return Ok(login(engine, drive, pacer).await?.into());
    }
    if let Some((existing, obtained_at, expires_at)) = held {
        let remaining = clock::describe(expires_at - now);
        if obtained_at > 0 && clock::ist_day_number(obtained_at) == clock::ist_day_number(now) {
            engine.stage_blocked(Stage::AutoLogin, "not needed; reused today's session");
            engine.stage_done(Stage::Authenticate, "reused today's session");
            engine.stage_done(Stage::TokenCache, format!("valid for another {remaining}"));
            println!("Reusing today's Dhan session, {remaining} left.");
            return Ok(existing);
        }
        engine.note(
            EventKind::Login,
            format!(
                "a session from an earlier day is on disk with {remaining} left, but nothing \
                 starts until today's login has run, so it is not being reused"
            ),
        );
    }
    Ok(scheduled_login(engine, pacer).await?.into())
}

pub(crate) async fn login(
    engine: &EngineState,
    drive: LoginDrive,
    pacer: &Pacer,
) -> Result<DhanSession> {
    if engine.switch_value(Switch::Kill) {
        bail!("{KILLED_NO_LOGIN}");
    }
    let config = Config::from_env()?;
    let _turn = LOGIN_TURN.lock().await;
    let _settled = LoginInFlight::started(engine);
    ATTEMPT_ANNOUNCED.store(false, Ordering::Relaxed);
    match interactive_login(&config, engine, drive, pacer).await {
        Ok(session) => {
            engine.login_succeeded();
            let remaining = clock::describe(session.expires_at - clock::now_seconds());
            println!("Dhan login complete. The session has been saved.");
            Notice::info(Topic::Login, "the Dhan login is complete")
                .fact("path", drive.label())
                .fact("attempts today", engine.snapshot().login.attempts)
                .fact("token valid for", remaining)
                .send();
            Ok(session)
        }
        Err(error) => {
            engine.login_failed(format!("{error:#}"));
            if !ATTEMPT_ANNOUNCED.swap(false, Ordering::Relaxed) {
                Notice::problem(Topic::Login, "a Dhan login attempt failed")
                    .fact("path", drive.label())
                    .fact("attempts today", engine.snapshot().login.attempts)
                    .error(format!("{error:#}"))
                    .next("the consent link is on the console; a login from there retries now")
                    .send();
            }
            Err(error)
        }
    }
}

async fn scheduled_login(engine: &EngineState, pacer: &Pacer) -> Result<DhanSession> {
    let mut exhausted_day: Option<i64> = None;
    let mut alerted_day: Option<i64> = None;

    loop {
        let now = clock::now_seconds();
        let today = clock::ist_day_number(now);
        let spent = exhausted_day == Some(today);

        if spent || !market::login_window_open(now) {
            let wait = market::seconds_until_login_open(now);
            let remaining = clock::describe(wait);
            let missed = !spent && market::login_window_missed(now, &calendar::current());
            if missed && alerted_day != Some(today) {
                alerted_day = Some(today);
                let detail = format!(
                    "the {} window has already passed and no login ran today, so the engine has \
                     no token and nothing downstream will start. Run one from the console with \
                     Run automated login or Start a fresh login.",
                    market::LOGIN_LABEL
                );
                engine.set_phase(Phase::Authenticating, detail.clone());
                engine.stage_blocked(Stage::AutoLogin, detail.clone());
                engine.note(EventKind::Problem, detail.clone());
                Notice::problem(
                    Topic::Login,
                    "no login ran today, so the engine has no token",
                )
                .fact("window", market::LOGIN_LABEL)
                .next(
                    "nothing downstream starts until you log in: use Run automated login or \
                         Start a fresh login on the console",
                )
                .send();
            } else if !spent && !missed {
                engine.set_phase(
                    Phase::Authenticating,
                    format!(
                        "no session for today; the next automatic login window is {} away ({})",
                        remaining,
                        market::LOGIN_LABEL
                    ),
                );
            }
            let requested = waited(engine, remaining, crate::market::clock::wait_of(wait)).await;
            if let Some(drive) = requested {
                return login(engine, drive, pacer).await;
            }
            continue;
        }

        let mut attempt = 0u32;
        let mut last_error = String::new();

        let scheduled = market::seconds_until_scheduled_login(clock::now_seconds());
        if scheduled > 0 {
            let remaining = clock::describe(scheduled);
            let detail = format!(
                "today's login is scheduled for {}, {remaining} away, inside the {} window",
                market::scheduled_login_label(clock::now_seconds()),
                market::LOGIN_LABEL
            );
            engine.set_phase(Phase::Authenticating, detail.clone());
            engine.stage_hold(Stage::AutoLogin, detail);
            let requested =
                waited(engine, remaining, crate::market::clock::wait_of(scheduled)).await;
            if let Some(drive) = requested {
                return login(engine, drive, pacer).await;
            }
            continue;
        }

        while attempt < MAX_WINDOW_ATTEMPTS && market::login_window_open(clock::now_seconds()) {
            attempt += 1;
            match login(engine, LoginDrive::Scheduled, pacer).await {
                Ok(session) => return Ok(session),
                Err(error) => last_error = format!("{error:#}"),
            }
            if browser::take_hopeless() {
                let detail = "Dhan refused the automated login in a way another try today cannot \
                              pass (a lockout, or an SMS OTP), so the automatic attempts stop \
                              here; log in from the console link";
                engine.note(EventKind::Problem, detail);
                Notice::problem(Topic::Login, "automatic logins stopped for today")
                    .error(last_error.clone())
                    .next(detail)
                    .send();
                break;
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
                wait_or_request(engine, RETRY_GAP.min(crate::market::clock::wait_of(left))).await
            {
                return login(engine, drive, pacer).await;
            }
        }

        exhausted_day = Some(today);
        let next = clock::describe(market::seconds_until_login_open(clock::now_seconds()));
        let detail = format!(
            "{attempt} automatic logins failed, the daily budget of {MAX_WINDOW_ATTEMPTS}; \
             next window in {next}. Last error: {last_error}"
        );
        engine.set_phase(Phase::AuthFailed, detail.clone());
        Notice::problem(
            Topic::Login,
            "every automatic login today failed, so the engine has no access token",
        )
        .fact("attempts", format!("{attempt} of {MAX_WINDOW_ATTEMPTS}"))
        .error(last_error)
        .next(format!(
            "no automatic retry until the {} window in {next}; a login from the console retries now",
            market::LOGIN_LABEL
        ))
        .send();
    }
}

fn announce_browser_failure(engine: &EngineState, drive: LoginDrive, error: &anyhow::Error) {
    ATTEMPT_ANNOUNCED.store(true, Ordering::Relaxed);
    Notice::problem(Topic::Login, "an automated Dhan login attempt failed")
        .fact("path", drive.label())
        .fact("attempts today", engine.snapshot().login.attempts)
        .fact(
            "next browser attempt",
            format!(
                "not before {} from now",
                clock::describe(browser::gap_after(browser::failures()) as i64)
            ),
        )
        .error(format!("{error:#}"))
        .next(
            "the consent link stays on the console for a manual login until this attempt times \
             out",
        )
        .send();
}

struct WindowWait<'engine>(&'engine EngineState);

struct LoginInFlight<'engine>(&'engine EngineState);

impl<'engine> LoginInFlight<'engine> {
    fn started(engine: &'engine EngineState) -> Self {
        engine.login_requested();
        Self(engine)
    }
}

impl Drop for LoginInFlight<'_> {
    fn drop(&mut self) {
        self.0.login_released();
    }
}

impl Drop for WindowWait<'_> {
    fn drop(&mut self) {
        self.0.login_window_wait(None);
    }
}

pub(crate) async fn waited(
    engine: &EngineState,
    remaining: String,
    wait: Duration,
) -> Option<LoginDrive> {
    engine.login_window_wait(Some(remaining));
    let _shown = WindowWait(engine);
    wait_or_request(engine, wait).await
}

async fn wait_or_request(engine: &EngineState, wait: Duration) -> Option<LoginDrive> {
    tokio::select! {
        () = tokio::time::sleep(wait) => None,
        () = engine.wait_for_login_request() => engine.take_login_request(),
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Automation {
    Drive(String),
    Skipped(&'static str),
}

pub(crate) fn automation_for(
    drive: LoginDrive,
    permitted: bool,
    endpoint: Option<String>,
) -> Automation {
    match drive {
        LoginDrive::Manual | LoginDrive::Cached => {
            Automation::Skipped("a manual login was requested, so the sidecar was skipped")
        }
        LoginDrive::Automated if !permitted => Automation::Skipped(
            "the broker automated login switch is off, so a forced automated login is refused \
             too; log in manually or turn the switch on",
        ),
        LoginDrive::Scheduled if !permitted => {
            Automation::Skipped("the broker automated login switch is off")
        }
        LoginDrive::Automated | LoginDrive::Scheduled => match endpoint {
            Some(endpoint) => Automation::Drive(endpoint),
            None => Automation::Skipped("DHAN_BROWSER_URL is not set, so there is no sidecar"),
        },
    }
}

async fn interactive_login(
    config: &Config,
    engine: &EngineState,
    drive: LoginDrive,
    pacer: &Pacer,
) -> Result<DhanSession> {
    let redirect = callback::redirect_url()?;
    let (_gate, mut candidates) = callback::begin(redirect.clone());

    let automation = automation_for(
        drive,
        engine.switch_value(Switch::BrokerAutomatedLogin),
        browser::endpoint(),
    );
    if matches!(automation, Automation::Drive(_)) {
        let cooldown = browser::cooldown();
        if cooldown > 0 {
            let detail = format!(
                "the last automated login failed, so the next browser attempt waits {} \
                 ({} failed in a row)",
                clock::describe(cooldown as i64),
                browser::failures()
            );
            engine.stage_hold(Stage::AutoLogin, detail.clone());
            engine.note(EventKind::Login, detail);
            tokio::time::sleep(Duration::from_secs(cooldown)).await;
        }
    }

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
    let login_url = match generate_consent(config, AUTH_BASE, pacer).await {
        Ok(url) => url,
        Err(error) => {
            engine.stage_failed(Stage::Authenticate, format!("{error:#}"));
            return Err(error);
        }
    };
    engine.login_consent(&login_url);
    println!("Open this Dhan login URL in your browser:\n{login_url}");
    println!("Callback will arrive at {redirect}");

    let deadline = Instant::now()
        + match automation {
            Automation::Drive(_) => AUTOMATED_TIMEOUT,
            Automation::Skipped(_) => LOGIN_TIMEOUT,
        };

    match automation {
        Automation::Drive(endpoint) => {
            engine.stage_begin(Stage::AutoLogin);
            engine.note(
                EventKind::Login,
                if drive == LoginDrive::Automated {
                    "the browser sidecar is driving the consent page, forced from the console"
                } else {
                    "the browser sidecar is driving the consent page"
                },
            );
            match browser::drive(&endpoint, (&login_url, redirect.as_str()), Account::Trading).await
            {
                Ok(token_id) => {
                    engine.stage_done(Stage::AutoLogin, "the sidecar returned a tokenId");
                    browser::record_success();
                    match exchange_token(config, &token_id, AUTH_BASE, pacer).await {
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
                    browser::record_failure(&format!("{error:#}"));
                    announce_browser_failure(engine, drive, &error);
                }
            }
        }
        Automation::Skipped(reason) => engine.stage_blocked(Stage::AutoLogin, reason),
    }
    let mut rejected = 0u32;

    loop {
        let candidate = timeout_at(deadline, candidates.recv())
            .await
            .map_err(|_| anyhow::anyhow!("Dhan browser login timed out"))?;
        let Some(token_id) = candidate else {
            bail!("Dhan callback channel closed before login completed");
        };

        match exchange_token(config, &token_id, AUTH_BASE, pacer).await {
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
