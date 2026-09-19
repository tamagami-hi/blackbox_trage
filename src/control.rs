use std::io::Write;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::market::session::MarketState;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Switch {
    BrokerAutomatedLogin,
    TelegramControl,
    TelegramUpdates,
    LiveTrading,
    Kill,
}

pub(crate) const ORDER: [Switch; 5] = [
    Switch::BrokerAutomatedLogin,
    Switch::TelegramControl,
    Switch::TelegramUpdates,
    Switch::LiveTrading,
    Switch::Kill,
];

impl Switch {
    pub(crate) const fn key(self) -> &'static str {
        match self {
            Self::BrokerAutomatedLogin => "broker_automated_login",
            Self::TelegramControl => "telegram_control",
            Self::TelegramUpdates => "telegram_updates",
            Self::LiveTrading => "live_trading",
            Self::Kill => "kill_switch",
        }
    }

    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::BrokerAutomatedLogin => "broker automated login",
            Self::TelegramControl => "telegram control",
            Self::TelegramUpdates => "telegram message updates",
            Self::LiveTrading => "live trading",
            Self::Kill => "kill switch",
        }
    }

    pub(crate) const fn description(self) -> &'static str {
        match self {
            Self::BrokerAutomatedLogin => {
                "Drive the Dhan consent page with the Playwright sidecar, using the account \
                 id and PIN from .env and a TOTP generated in process. Off means the consent \
                 URL is published for a human instead."
            }
            Self::TelegramControl => {
                "Accept inbound commands from the configured group so the bot can change trade \
                 configuration, report status and hand over master control."
            }
            Self::TelegramUpdates => {
                "Send outbound updates for trades, feed telemetry and login failures."
            }
            Self::LiveTrading => {
                "Place real orders. Cannot be switched off during a live session; use the kill \
                 switch for that."
            }
            Self::Kill => {
                "Halt everything. The engine stops its cycle and releases the feed. During a \
                 live session it also exits open positions, profit or loss."
            }
        }
    }

    pub(crate) fn from_key(key: &str) -> Option<Self> {
        ORDER.iter().copied().find(|switch| switch.key() == key)
    }
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub(crate) struct Settings {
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

impl Settings {
    pub(crate) const fn value(&self, switch: Switch) -> bool {
        match switch {
            Switch::BrokerAutomatedLogin => self.broker_automated_login,
            Switch::TelegramControl => self.telegram_control,
            Switch::TelegramUpdates => self.telegram_updates,
            Switch::LiveTrading => self.live_trading,
            Switch::Kill => self.kill_switch,
        }
    }

    pub(crate) const fn set(&mut self, switch: Switch, value: bool) {
        match switch {
            Switch::BrokerAutomatedLogin => self.broker_automated_login = value,
            Switch::TelegramControl => self.telegram_control = value,
            Switch::TelegramUpdates => self.telegram_updates = value,
            Switch::LiveTrading => self.live_trading = value,
            Switch::Kill => self.kill_switch = value,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Environment {
    pub(crate) browser_configured: bool,
    pub(crate) telegram_configured: bool,
    pub(crate) execution_built: bool,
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
        Switch::LiveTrading if !environment.execution_built => (
            false,
            "no order execution path exists yet, so this would arm nothing".to_owned(),
        ),
        _ => (true, String::new()),
    }
}

pub(crate) fn locked(switch: Switch, settings: &Settings, environment: &Environment) -> bool {
    switch == Switch::LiveTrading && settings.live_trading && environment.market.is_tradeable()
}

pub(crate) fn view(settings: &Settings, environment: &Environment) -> Vec<SwitchView> {
    ORDER
        .iter()
        .copied()
        .map(|switch| {
            let (available, mut reason) = availability(switch, environment);
            let locked = locked(switch, settings, environment);
            if locked && reason.is_empty() {
                reason = "a live session is in progress; use the kill switch".to_owned();
            }
            SwitchView {
                key: switch.key(),
                label: switch.label(),
                description: switch.description(),
                value: settings.value(switch),
                available,
                locked,
                reason,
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
#[path = "../tests/control/switches.rs"]
mod tests;
