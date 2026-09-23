use std::io::Write;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::market::session::MarketState;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Switch {
    EngineRun,
    EngineAutoStart,
    BrokerAutomatedLogin,
    TelegramControl,
    TelegramUpdates,
    LiveTrading,
    Kill,
}

pub(crate) const ORDER: [Switch; 7] = [
    Switch::EngineRun,
    Switch::EngineAutoStart,
    Switch::BrokerAutomatedLogin,
    Switch::TelegramControl,
    Switch::TelegramUpdates,
    Switch::LiveTrading,
    Switch::Kill,
];

impl Switch {
    pub(crate) const fn key(self) -> &'static str {
        match self {
            Self::EngineRun => "engine_run",
            Self::EngineAutoStart => "engine_auto_start",
            Self::BrokerAutomatedLogin => "broker_automated_login",
            Self::TelegramControl => "telegram_control",
            Self::TelegramUpdates => "telegram_updates",
            Self::LiveTrading => "live_trading",
            Self::Kill => "kill_switch",
        }
    }

    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::EngineRun => "engine run",
            Self::EngineAutoStart => "engine auto start",
            Self::BrokerAutomatedLogin => "broker automated login",
            Self::TelegramControl => "telegram control",
            Self::TelegramUpdates => "telegram message updates",
            Self::LiveTrading => "live trading",
            Self::Kill => "kill switch",
        }
    }

    pub(crate) const fn description(self) -> &'static str {
        match self {
            Self::EngineRun => {
                "Whether the engine is running. This is the run state itself, not a request \
                 beside it, so the console reads one value. Turning it off does not stop dead: \
                 it stops opening and keeps closing, working every open box until the book is \
                 flat, and only then halts. The feed stays up throughout, because exiting needs \
                 prices. Automatic mode stops entries at 15:20 and halts at 15:30, making those \
                 ten minutes the budget for getting flat. To abandon positions rather than close \
                 them, use the kill switch — that difference is why both exist."
            }
            Self::EngineAutoStart => {
                "Turns the engine switch on at 09:15 on a trading day, stops new entries at \
                 15:20, and halts at 15:30. It fires on those edges only; an engine stopped by \
                 hand at 11:00 stays stopped for the day. The 15:30 stop happens whether this is \
                 on or off, because the engine switch is never carried into the next session."
            }
            Self::BrokerAutomatedLogin => {
                "Drives the Dhan consent page with the Playwright sidecar, using the account id \
                 and PIN from .env and a TOTP generated in process. Scheduled attempts run only \
                 inside the 08:00-08:30 IST window, five per day. While it is off no automated \
                 login runs by any path, including the console's forced one; the consent URL is \
                 published for a human to open instead, and a manual login still works."
            }
            Self::TelegramControl => {
                "Accepts inbound commands from the configured group, so the bot can change trade \
                 configuration, report status, check the feed and hand over master control. The \
                 group is the only authority; commands from anywhere else are ignored."
            }
            Self::TelegramUpdates => {
                "Sends outbound notifications for trades, feed telemetry and login failures. \
                 Messages are batched per box rather than per leg, because one busy moment would \
                 otherwise reach the twenty-per-minute group ceiling."
            }
            Self::LiveTrading => {
                "Places real orders instead of paper ones. This cannot be switched off while a \
                 session is live, deliberately: use the kill switch to stop trading mid-session."
            }
            Self::Kill => {
                "Halts the engine and releases the feed. With no live position open that is \
                 immediate and every execution command is refused. With live positions open it \
                 first forces them closed at whatever the market gives, profit or loss, ignoring \
                 every economic exit condition: the feed stays up for prices, exits and unwinds \
                 are worked until the book is flat, no entry is accepted under any circumstance, \
                 and the halt lands the moment nothing is open. So it takes as long as getting \
                 flat takes, and the one thing it will not do is abandon money. Paper positions \
                 are not drained. The state survives a restart, so the engine comes back halted."
            }
        }
    }

    pub(crate) fn from_key(key: &str) -> Option<Self> {
        ORDER.iter().copied().find(|switch| switch.key() == key)
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(crate) struct Settings {
    #[serde(default = "enabled")]
    pub(crate) engine_run: bool,
    #[serde(default = "enabled")]
    pub(crate) engine_auto_start: bool,
    #[serde(default)]
    pub(crate) broker_automated_login: bool,
    #[serde(default)]
    pub(crate) telegram_control: bool,
    #[serde(default)]
    pub(crate) telegram_updates: bool,
    #[serde(default)]
    pub(crate) live_trading: bool,
    #[serde(default)]
    pub(crate) kill_switch: bool,
}

const fn enabled() -> bool {
    true
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            engine_run: enabled(),
            engine_auto_start: enabled(),
            broker_automated_login: false,
            telegram_control: false,
            telegram_updates: false,
            live_trading: false,
            kill_switch: false,
        }
    }
}

impl Settings {
    pub(crate) const fn value(&self, switch: Switch) -> bool {
        match switch {
            Switch::EngineRun => self.engine_run,
            Switch::EngineAutoStart => self.engine_auto_start,
            Switch::BrokerAutomatedLogin => self.broker_automated_login,
            Switch::TelegramControl => self.telegram_control,
            Switch::TelegramUpdates => self.telegram_updates,
            Switch::LiveTrading => self.live_trading,
            Switch::Kill => self.kill_switch,
        }
    }

    pub(crate) const fn set(&mut self, switch: Switch, value: bool) {
        match switch {
            Switch::EngineRun => self.engine_run = value,
            Switch::EngineAutoStart => self.engine_auto_start = value,
            Switch::BrokerAutomatedLogin => self.broker_automated_login = value,
            Switch::TelegramControl => self.telegram_control = value,
            Switch::TelegramUpdates => self.telegram_updates = value,
            Switch::LiveTrading => self.live_trading = value,
            Switch::Kill => self.kill_switch = value,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Drain {
    Killed,
    EntriesClosed,
    Halting,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum RunState {
    Running,
    Draining(Drain),
    #[default]
    Stopped,
}

impl RunState {
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Running => "running",
            Self::Draining(_) => "draining",
            Self::Stopped => "stopped",
        }
    }

    pub(crate) const fn detail(self) -> Option<&'static str> {
        match self {
            Self::Running => None,
            Self::Draining(Drain::Killed) => Some(
                "the kill switch is engaged with live exposure open, so the book is being \
                 closed at whatever the market gives before the engine halts",
            ),
            Self::Draining(Drain::EntriesClosed) => {
                Some("entries closed at 15:20; open boxes are being closed before the 15:30 stop")
            }
            Self::Draining(Drain::Halting) => {
                Some("the engine is stopping, so open boxes are being closed before it halts")
            }
            Self::Stopped => Some("the engine is stopped; nothing is evaluated or dispatched"),
        }
    }

    pub(crate) const fn admits_entries(self) -> bool {
        matches!(self, Self::Running)
    }

    pub(crate) const fn admits_exits(self) -> bool {
        !matches!(self, Self::Stopped)
    }

    pub(crate) const fn closes_unconditionally(self) -> bool {
        matches!(self, Self::Draining(_))
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct Authority {
    pub(crate) killed: bool,
    pub(crate) running: bool,
    pub(crate) entries_open: bool,
    pub(crate) live_permitted: bool,
}

impl Authority {
    pub(crate) const KILLED: &'static str =
        "the kill switch is engaged and the book is flat, so every command is refused";
    pub(crate) const LIVE_OFF: &'static str =
        "live trading is off, so a live entry is refused before it is dispatched";
    pub(crate) const STOPPED: &'static str =
        "the engine is stopped, so nothing is evaluated and no order is proposed";
    pub(crate) const DRAINING: &'static str =
        "the engine is draining, so an entry is refused while the open boxes are closed";

    pub(crate) fn of(settings: &Settings, market: MarketState, unix_seconds: i64) -> Self {
        let running = settings.engine_run && market.is_tradeable() && !settings.kill_switch;
        Self {
            killed: settings.kill_switch,
            running,
            entries_open: running && crate::market::session::entries_open(unix_seconds),
            live_permitted: settings.live_trading,
        }
    }

    pub(crate) const fn state(&self, exposed: bool, live_exposed: bool) -> RunState {
        if self.killed {
            if live_exposed {
                return RunState::Draining(Drain::Killed);
            }
            return RunState::Stopped;
        }
        if self.entries_open {
            return RunState::Running;
        }
        if !exposed {
            return RunState::Stopped;
        }
        if self.running {
            RunState::Draining(Drain::EntriesClosed)
        } else {
            RunState::Draining(Drain::Halting)
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Environment {
    pub(crate) browser_configured: bool,
    pub(crate) telegram_configured: bool,
    pub(crate) live_execution_built: bool,
    pub(crate) market: MarketState,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct SwitchView {
    pub(crate) key: &'static str,
    pub(crate) label: &'static str,
    pub(crate) description: &'static str,
    pub(crate) value: bool,
    pub(crate) available: bool,
    pub(crate) locked: bool,
    pub(crate) reason: String,
}

pub(crate) fn availability(switch: Switch, environment: &Environment) -> (bool, String) {
    match switch {
        Switch::BrokerAutomatedLogin if !environment.browser_configured => (
            false,
            "DHAN_BROWSER_URL is not set, so there is no sidecar to call".to_owned(),
        ),
        Switch::TelegramUpdates if !environment.telegram_configured => (
            false,
            "TELEGRAM_BOT_TOKEN and TELEGRAM_CHAT_ID are not both set".to_owned(),
        ),
        Switch::TelegramControl => (
            false,
            "inbound Telegram is not built; the notifier is outbound only".to_owned(),
        ),
        Switch::LiveTrading if !environment.live_execution_built => (
            false,
            "only paper execution is built; no code can place an order with a broker yet"
                .to_owned(),
        ),
        _ => (true, String::new()),
    }
}

pub(crate) fn refusal(
    switch: Switch,
    settings: &Settings,
    environment: &Environment,
    wanted: bool,
) -> Option<String> {
    let (available, reason) = availability(switch, environment);
    if !available {
        return Some(reason);
    }
    match switch {
        Switch::EngineRun if !environment.market.is_tradeable() => Some(format!(
            "the engine only runs inside {}, and the market is {}; a switch settable to a state \
             it cannot act on would lie",
            crate::market::session::MARKET_LABEL,
            environment.market.label()
        )),
        Switch::LiveTrading if settings.live_trading && environment.market.is_tradeable() => {
            (!wanted).then(|| "a live session is in progress; use the kill switch".to_owned())
        }
        _ => None,
    }
}

pub(crate) fn view(settings: &Settings, environment: &Environment) -> Vec<SwitchView> {
    ORDER
        .iter()
        .copied()
        .map(|switch| {
            let (available, reason) = availability(switch, environment);
            let held = settings.value(switch);
            let refused = refusal(switch, settings, environment, !held);
            SwitchView {
                key: switch.key(),
                label: switch.label(),
                description: switch.description(),
                value: held,
                available,
                locked: available && refused.is_some(),
                reason: refused.unwrap_or(reason),
            }
        })
        .collect()
}

pub(crate) fn path() -> PathBuf {
    crate::config::data_path("data/settings.json")
}

pub(crate) fn load(path: &Path) -> Settings {
    let Ok(bytes) = std::fs::read(path) else {
        return Settings::default();
    };
    match serde_json::from_slice(&bytes) {
        Ok(settings) => settings,
        Err(error) => {
            eprintln!("ignoring unreadable {}: {error}", path.display());
            Settings::default()
        }
    }
}

pub(crate) fn save(path: &Path, settings: &Settings) -> Result<()> {
    let parent = path.parent().context("settings path has no directory")?;
    std::fs::create_dir_all(parent).context("cannot create the settings directory")?;
    let mut temporary =
        tempfile::NamedTempFile::new_in(parent).context("cannot create a settings temp file")?;
    let bytes = serde_json::to_vec_pretty(settings).context("cannot encode settings")?;
    temporary
        .write_all(&bytes)
        .context("cannot write settings")?;
    temporary
        .as_file()
        .sync_all()
        .context("cannot flush settings")?;
    temporary
        .persist(path)
        .map_err(|_| anyhow::anyhow!("cannot replace settings"))?;
    Ok(())
}

#[cfg(test)]
#[path = "../../tests/control/switches.rs"]
mod tests;
