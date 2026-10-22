use std::io::Write;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use super::algorithms::{Algorithm, Algorithms};

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Switch {
    EngineRun,
    EngineAutoStart,
    BrokerAutomatedLogin,
    TelegramUpdates,
    LiveTrading,
    Kill,
}

pub(crate) const ORDER: [Switch; 6] = [
    Switch::EngineRun,
    Switch::EngineAutoStart,
    Switch::BrokerAutomatedLogin,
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
            Self::TelegramUpdates => "telegram message updates",
            Self::LiveTrading => "live trading",
            Self::Kill => "kill switch",
        }
    }

    pub(crate) const fn description(self) -> &'static str {
        match self {
            Self::EngineRun => {
                "Whether the engine is running. It can be switched at any time; outside market \
                 hours it stays on and acts when the market opens. Turning it off does not stop \
                 dead: it stops opening and keeps closing, working every open box until the book \
                 is flat, and only then halts. The feed stays up throughout, because exiting \
                 needs prices. To abandon positions rather than close them, use the kill switch \
                 — that difference is why both exist."
            }
            Self::EngineAutoStart => {
                "The only switch that acts on the clock. While it is on, it turns the engine on \
                 at 09:15 on a trading day, stops new entries at 15:20, and turns the engine off \
                 at 15:30. It fires on those edges only; an engine stopped by hand at 11:00 stays \
                 stopped for the day. While it is off, nothing moves the engine switch but you."
            }
            Self::BrokerAutomatedLogin => {
                "Drives the Dhan consent page with the Playwright sidecar, using the account id \
                 and PIN from .env and a TOTP generated in process. Scheduled attempts run only \
                 inside the 08:00-08:30 IST window, five per day. While it is off no automated \
                 login runs by any path, including the console's forced one; the consent URL is \
                 published for a human to open instead, and a manual login still works."
            }
            Self::TelegramUpdates => {
                "Sends outbound notifications for trades, feed telemetry and login failures. \
                 Messages are batched per box rather than per leg, because one busy moment would \
                 otherwise reach the twenty-per-minute group ceiling."
            }
            Self::LiveTrading => {
                "The permit for live orders. While it is on, an algorithm whose own mode is live \
                 on the Algorithms panel places real orders with Dhan; while it is off, every \
                 algorithm trades on paper, whatever its mode. It can be switched either way at \
                 any time. Each box stays on the venue it opened on: a live box is still closed \
                 on the broker after the switch goes off, and a paper box never reaches Dhan \
                 after it goes on. It starts off and turns on only by hand."
            }
            Self::Kill => {
                "Halts the engine and releases the feed. With no live position open that is \
                 immediate and every execution command is refused. With live positions open it \
                 first forces them closed at whatever the market gives, profit or loss, ignoring \
                 every economic exit condition: the feed stays up for prices, exits and unwinds \
                 are worked until the book is flat, no entry is accepted under any circumstance, \
                 and the halt lands the moment nothing is open. So it takes as long as getting \
                 flat takes, and the one thing it will not do is abandon money. Paper positions \
                 are not drained. It sits at the top of the chain: neither account logs in, and \
                 no call goes to the broker but the orders and quotes a drain needs while a live \
                 position is open; once the book is flat nothing is sent at all, and lifting it \
                 lets everything resume. The state survives a restart, so the engine comes back \
                 halted."
            }
        }
    }

    pub(crate) fn from_key(key: &str) -> Option<Self> {
        ORDER.iter().copied().find(|switch| switch.key() == key)
    }

    pub(crate) fn from_name(name: &str) -> Option<Self> {
        match name {
            "engine" => Some(Self::EngineRun),
            "autostart" | "auto_start" => Some(Self::EngineAutoStart),
            "login" => Some(Self::BrokerAutomatedLogin),
            "updates" => Some(Self::TelegramUpdates),
            "live" => Some(Self::LiveTrading),
            "kill" => Some(Self::Kill),
            other => Self::from_key(other),
        }
    }

    pub(crate) const fn safe_value(self) -> bool {
        matches!(self, Self::Kill)
    }

    const fn bit(self) -> u8 {
        match self {
            Self::EngineRun => 1,
            Self::EngineAutoStart => 1 << 1,
            Self::BrokerAutomatedLogin => 1 << 2,
            Self::TelegramUpdates => 1 << 4,
            Self::LiveTrading => 1 << 5,
            Self::Kill => 1 << 6,
        }
    }
}

const fn on_off(value: bool) -> &'static str {
    if value { "on" } else { "off" }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub(crate) struct Settings {
    #[serde(default = "enabled")]
    pub(crate) engine_run: bool,
    #[serde(default = "enabled")]
    pub(crate) engine_auto_start: bool,
    #[serde(default)]
    pub(crate) broker_automated_login: bool,
    #[serde(default)]
    pub(crate) telegram_updates: bool,
    #[serde(default)]
    pub(crate) live_trading: bool,
    #[serde(default)]
    pub(crate) kill_switch: bool,
    #[serde(default)]
    pub(crate) engine_run_day: Option<i64>,
    #[serde(default = "enabled")]
    pub(crate) console_master: bool,
    #[serde(default)]
    pub(crate) deactivated: u8,
    #[serde(default)]
    pub(crate) algorithms: Algorithms,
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
            telegram_updates: false,
            live_trading: false,
            kill_switch: false,
            engine_run_day: None,
            console_master: enabled(),
            deactivated: 0,
            algorithms: Algorithms::default(),
        }
    }
}

impl Settings {
    pub(crate) const fn value(&self, switch: Switch) -> bool {
        match switch {
            Switch::EngineRun => self.engine_run,
            Switch::EngineAutoStart => self.engine_auto_start,
            Switch::BrokerAutomatedLogin => self.broker_automated_login,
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
            Switch::TelegramUpdates => self.telegram_updates = value,
            Switch::LiveTrading => self.live_trading = value,
            Switch::Kill => self.kill_switch = value,
        }
    }

    pub(crate) const fn switched(self, switch: Switch, value: bool, day: i64) -> Self {
        let mut updated = self;
        updated.set(switch, value);
        if matches!(switch, Switch::EngineRun) {
            updated.engine_run_day = if value { Some(day) } else { None };
        }
        updated
    }

    pub(crate) const fn is_deactivated(&self, switch: Switch) -> bool {
        self.deactivated & switch.bit() != 0
    }

    pub(crate) const fn with_deactivated(self, switch: Switch, deactivated: bool) -> Self {
        let mut updated = self;
        updated.deactivated = if deactivated {
            self.deactivated | switch.bit()
        } else {
            self.deactivated & !switch.bit()
        };
        updated
    }

    pub(crate) const fn with_console_master(self, master: bool) -> Self {
        let mut updated = self;
        updated.console_master = master;
        updated
    }

    pub(crate) const fn live_for(&self, algorithm: Algorithm) -> bool {
        self.live_trading && self.algorithms.of(algorithm).live_selected()
    }

    pub(crate) fn run_carried(&self, today: i64) -> bool {
        self.engine_auto_start
            && self.engine_run
            && self.engine_run_day.is_some_and(|day| day != today)
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Environment {
    pub(crate) browser_configured: bool,
    pub(crate) telegram_configured: bool,
    pub(crate) live_execution_built: bool,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct SwitchView {
    pub(crate) key: &'static str,
    pub(crate) label: &'static str,
    pub(crate) description: &'static str,
    pub(crate) value: bool,
    pub(crate) available: bool,
    pub(crate) deactivated: bool,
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
        Switch::LiveTrading if !environment.live_execution_built => (
            false,
            "only paper execution is built; no code can place an order with a broker yet"
                .to_owned(),
        ),
        _ => (true, String::new()),
    }
}

pub(crate) fn deactivation_refusal(
    settings: &Settings,
    switch: Switch,
    wanted: bool,
) -> Option<String> {
    (settings.is_deactivated(switch) && wanted != switch.safe_value()).then(|| {
        format!(
            "{} is deactivated from Telegram; only /activate from the operator releases it, and \
             turning it {} still works",
            switch.label(),
            on_off(switch.safe_value())
        )
    })
}

pub(crate) fn refusal(switch: Switch, environment: &Environment, wanted: bool) -> Option<String> {
    let (available, reason) = availability(switch, environment);
    (!available && wanted).then_some(reason)
}

pub(crate) fn view(settings: &Settings, environment: &Environment) -> Vec<SwitchView> {
    ORDER
        .iter()
        .copied()
        .map(|switch| {
            let (available, reason) = availability(switch, environment);
            let value = settings.value(switch);
            let deactivated = settings.is_deactivated(switch);
            let (available, reason) = if deactivated && value == switch.safe_value() {
                (
                    false,
                    "deactivated from Telegram; only /activate from the operator releases it"
                        .to_owned(),
                )
            } else {
                (available, reason)
            };
            SwitchView {
                key: switch.key(),
                label: switch.label(),
                description: switch.description(),
                value,
                available,
                deactivated,
                reason,
            }
        })
        .collect()
}

#[cfg(not(test))]
pub(crate) fn path() -> PathBuf {
    crate::config::data_path("data/settings.json")
}

#[cfg(test)]
pub(crate) fn path() -> PathBuf {
    std::env::temp_dir()
        .join(format!("blackbox-trage-tests-{}", std::process::id()))
        .join("settings.json")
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
