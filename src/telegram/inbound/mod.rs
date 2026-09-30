pub(crate) mod answers;
pub(crate) mod code;
pub(crate) mod command;
pub(crate) mod gate;
pub(crate) mod seed;

use std::time::Duration;

use serde::Deserialize;

use crate::control::Switch;
use crate::otp::now_seconds;
use crate::server::state::EngineState;
use crate::server::state::views::EventKind;

use super::channel::Channel;
use super::{Notice, Topic};
use code::{CodeGuard, Refusal};
use command::{Action, Request};
use gate::{Authority, Sender, Stranger, Verdict};

const TOKEN_VARIABLE: &str = "TELEGRAM_BOT_TOKEN";
const CHAT_VARIABLE: &str = "TELEGRAM_CHAT_ID";
const OPERATOR_VARIABLE: &str = "TELEGRAM_OPERATOR_ID";
const POLL_SECONDS: u64 = 30;
const HTTP_TIMEOUT: Duration = Duration::from_secs(POLL_SECONDS + 15);
const RETRY_AFTER_ERROR: Duration = Duration::from_secs(5);
const RETRY_AFTER_CONFLICT: Duration = Duration::from_secs(30);
const HTTP_CONFLICT: u16 = 409;

#[derive(Deserialize)]
struct Updates {
    ok: bool,
    #[serde(default)]
    result: Vec<Update>,
    description: Option<String>,
}

#[derive(Deserialize)]
struct Update {
    update_id: i64,
    message: Option<Message>,
}

#[derive(Deserialize)]
struct Message {
    chat: Chat,
    from: Option<User>,
    text: Option<String>,
}

#[derive(Deserialize)]
struct Chat {
    id: i64,
}

#[derive(Deserialize)]
struct User {
    id: i64,
}

enum Fetch {
    Conflict,
    Failed(String),
}

fn variable(name: &str) -> Option<String> {
    std::env::var(name)
        .ok()
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
}

pub(crate) fn authority() -> Option<Authority> {
    Some(Authority {
        chat_id: variable(CHAT_VARIABLE)?.parse().ok()?,
        operator_id: variable(OPERATOR_VARIABLE)?.parse().ok()?,
    })
}

pub(crate) fn operator_configured() -> bool {
    variable(OPERATOR_VARIABLE).is_some_and(|value| value.parse::<i64>().is_ok())
}

pub(crate) async fn run(state: EngineState) {
    let enrolled = tokio::task::spawn_blocking(|| seed::refresh_enrolled(&seed::path()))
        .await
        .unwrap_or(false);
    let (Some(token), Some(authority), Some(channel)) =
        (variable(TOKEN_VARIABLE), authority(), Channel::from_env())
    else {
        println!(
            "Telegram commands are not polled: {TOKEN_VARIABLE}, {CHAT_VARIABLE} and \
             {OPERATOR_VARIABLE} must all be set"
        );
        return;
    };
    println!(
        "Telegram commands are polled for operator {}; authenticator {}",
        authority.operator_id,
        if enrolled { "enrolled" } else { "not enrolled" }
    );

    let Ok(client) = reqwest::Client::builder().timeout(HTTP_TIMEOUT).build() else {
        eprintln!("cannot build the Telegram command client; commands are not polled");
        return;
    };
    let mut offset = skip_backlog(&client, &token).await;
    let mut guard = CodeGuard::default();
    let mut conflict_reported = false;
    loop {
        match fetch(&client, &token, offset, POLL_SECONDS).await {
            Ok(updates) => {
                conflict_reported = false;
                for update in updates {
                    offset = Some(update.update_id + 1);
                    if let Some(message) = update.message {
                        handle(&state, &channel, authority, &mut guard, message).await;
                    }
                }
            }
            Err(Fetch::Conflict) => {
                if !conflict_reported {
                    Notice::problem(
                        Topic::Control,
                        "another process is reading this bot's commands, so this engine cannot",
                    )
                    .next(
                        "give each engine its own TELEGRAM_BOT_TOKEN; two engines on one bot \
                         would both obey every command",
                    )
                    .send();
                    conflict_reported = true;
                }
                tokio::time::sleep(RETRY_AFTER_CONFLICT).await;
            }
            Err(Fetch::Failed(detail)) => {
                eprintln!("Telegram command poll failed: {detail}");
                tokio::time::sleep(RETRY_AFTER_ERROR).await;
            }
        }
    }
}

async fn skip_backlog(client: &reqwest::Client, token: &str) -> Option<i64> {
    match fetch(client, token, Some(-1), 0).await {
        Ok(updates) => updates.last().map(|update| update.update_id + 1),
        Err(_) => None,
    }
}

async fn fetch(
    client: &reqwest::Client,
    token: &str,
    offset: Option<i64>,
    timeout: u64,
) -> Result<Vec<Update>, Fetch> {
    let url = format!("https://api.telegram.org/bot{token}/getUpdates");
    let mut body = serde_json::json!({
        "timeout": timeout,
        "allowed_updates": ["message"],
    });
    if let Some(offset) = offset {
        body["offset"] = serde_json::json!(offset);
    }
    let response = client
        .post(&url)
        .json(&body)
        .send()
        .await
        .map_err(|_| Fetch::Failed("the getUpdates request did not complete".to_owned()))?;
    let status = response.status().as_u16();
    if status == HTTP_CONFLICT {
        return Err(Fetch::Conflict);
    }
    let parsed: Updates = response
        .json()
        .await
        .map_err(|_| Fetch::Failed(format!("getUpdates returned HTTP {status} without JSON")))?;
    if !parsed.ok {
        return Err(Fetch::Failed(super::channel::refusal(
            status,
            parsed.description.as_deref(),
        )));
    }
    Ok(parsed.result)
}

async fn handle(
    state: &EngineState,
    channel: &Channel,
    authority: Authority,
    guard: &mut CodeGuard,
    message: Message,
) {
    let sender = Sender {
        chat_id: message.chat.id,
        user_id: message.from.map(|user| user.id),
    };
    let Some(text) = message.text else {
        return;
    };
    match gate::decide(authority, sender, &text) {
        Verdict::Silent => {}
        Verdict::Ignore(stranger) => state.note(EventKind::Problem, ignored(stranger, sender)),
        Verdict::Reply(answer) => reply(channel, &answer).await,
        Verdict::Act(request) => {
            let answer = act(state, guard, request).await;
            reply(channel, &answer).await;
        }
    }
}

fn ignored(stranger: Stranger, sender: Sender) -> String {
    match stranger {
        Stranger::Chat => format!(
            "a Telegram message from chat {} was ignored; only {CHAT_VARIABLE} is read",
            sender.chat_id
        ),
        Stranger::User => format!(
            "a Telegram message from user {} was ignored; only {OPERATOR_VARIABLE} may command",
            sender
                .user_id
                .map_or_else(|| "unknown".to_owned(), |id| id.to_string())
        ),
    }
}

async fn reply(channel: &Channel, text: &str) {
    if let Err(error) = channel.send(text).await {
        eprintln!("Telegram command reply failed: {error:#}");
    }
}

async fn act(state: &EngineState, guard: &mut CodeGuard, request: Request) -> String {
    if request.action.needs_code()
        && let Err(reason) = authorise(guard, request.code.clone()).await
    {
        return answers::refused(&reason);
    }
    perform(state, request).await
}

async fn authorise(guard: &mut CodeGuard, code: Option<String>) -> Result<(), String> {
    let path = seed::path();
    let loaded = tokio::task::spawn_blocking({
        let path = path.clone();
        move || seed::load(&path)
    })
    .await
    .ok()
    .flatten();
    let Some(seed) = loaded else {
        return Err("no authenticator is enrolled; enrol one on the console first".to_owned());
    };
    let now = now_seconds();
    match guard.check(&seed.secret, code.as_deref(), seed.last_step, now) {
        Ok(step) => {
            tokio::task::spawn_blocking(move || seed::record_step(&path, &seed.secret, step))
                .await
                .map_err(|error| format!("the code could not be recorded: {error}"))?
                .map_err(|error| format!("{error:#}"))
        }
        Err(refusal) => {
            if let Refusal::Wrong {
                locked_until: Some(_),
            } = refusal
            {
                Notice::problem(
                    Topic::Control,
                    "telegram commands that need a code are locked after repeated wrong codes",
                )
                .next("if these were not yours, turn telegram control off on the console")
                .send();
            }
            Err(refusal.reason(now))
        }
    }
}

fn on_off(value: bool) -> &'static str {
    if value { "on" } else { "off" }
}

async fn switch(state: &EngineState, switch: Switch, value: bool) -> String {
    match state.switch_set(switch, value).await {
        Ok(view) => answers::done(&format!("{} is {}", view.label, on_off(view.value))),
        Err(reason) => answers::refused(&reason),
    }
}

async fn master(state: &EngineState, master: bool) -> String {
    let name = if master { "master" } else { "spectator" };
    match state.console_master_set(master).await {
        Ok(true) => answers::done(&format!("the website is {name}")),
        Ok(false) => answers::unchanged(&format!("the website was already {name}")),
        Err(reason) => answers::refused(&reason),
    }
}

async fn activation(state: &EngineState, target: Option<Switch>, deactivated: bool) -> String {
    let Some(target) = target else {
        return command::help();
    };
    let name = if deactivated {
        "deactivated"
    } else {
        "activated"
    };
    match state.telegram_deactivate_set(target, deactivated).await {
        Ok(true) => answers::done(&format!("{} is {name}", target.label())),
        Ok(false) => answers::unchanged(&format!("{} was already {name}", target.label())),
        Err(reason) => answers::refused(&reason),
    }
}

async fn perform(state: &EngineState, request: Request) -> String {
    match request.action {
        Action::Status => state.telegram_status(),
        Action::Help => command::help(),
        Action::Master => master(state, true).await,
        Action::Spectator => master(state, false).await,
        Action::LiveOn => switch(state, Switch::LiveTrading, true).await,
        Action::LiveOff => switch(state, Switch::LiveTrading, false).await,
        Action::EngineOn => switch(state, Switch::EngineRun, true).await,
        Action::EngineOff => switch(state, Switch::EngineRun, false).await,
        Action::Kill => switch(state, Switch::Kill, true).await,
        Action::Unkill => switch(state, Switch::Kill, false).await,
        Action::Activate => activation(state, request.target, false).await,
        Action::Deactivate => activation(state, request.target, true).await,
    }
}
