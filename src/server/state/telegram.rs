use serde::Serialize;

use crate::control::{ORDER, Switch};
use crate::telegram::inbound::gate::Standing;

use super::{EngineState, now_millis};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize)]
pub(crate) struct TelegramView {
    pub(crate) master: bool,
    pub(crate) operator_configured: bool,
    pub(crate) code_enrolled: bool,
}

impl TelegramView {
    pub(crate) fn current(master: bool) -> Self {
        Self {
            master,
            operator_configured: crate::telegram::inbound::operator_configured(),
            code_enrolled: crate::telegram::inbound::seed::is_enrolled(),
        }
    }
}

const fn switched(on: bool) -> &'static str {
    if on { "on" } else { "off" }
}

impl EngineState {
    pub(crate) fn telegram_standing(&self) -> Standing {
        let settings = self.snapshot().settings;
        Standing {
            control: settings.telegram_control,
            master: settings.telegram_master,
        }
    }

    pub(crate) async fn telegram_master_set(&self, master: bool) -> Result<bool, String> {
        let settings = self.snapshot().settings;
        let updated = settings.with_telegram_master(master);
        if updated == settings {
            return Ok(false);
        }
        let announcement = if updated.telegram_master {
            "telegram took master control: commands from the operator are obeyed"
        } else {
            "telegram is spectator: it reports and changes nothing"
        };
        self.persist(updated, announcement.to_owned()).await?;
        Ok(true)
    }

    pub(crate) async fn telegram_deactivate_set(
        &self,
        switch: Switch,
        deactivated: bool,
    ) -> Result<bool, String> {
        if !switch.deactivatable() {
            return Err(format!("{} cannot be deactivated", switch.label()));
        }
        let settings = self.snapshot().settings;
        let updated = settings.with_deactivated(switch, deactivated);
        if updated == settings {
            return Ok(false);
        }
        let announcement = if deactivated {
            format!(
                "{} was deactivated from Telegram: it is locked on the console and in Telegram, \
                 except turning it {}",
                switch.label(),
                switched(switch.safe_value())
            )
        } else {
            format!("{} was activated from Telegram", switch.label())
        };
        self.persist(updated, announcement).await?;
        Ok(true)
    }

    pub(crate) fn telegram_status(&self) -> String {
        let snapshot = self.snapshot();
        let settings = snapshot.settings;
        let deactivated: Vec<&str> = ORDER
            .iter()
            .filter(|switch| settings.is_deactivated(**switch))
            .map(|switch| switch.label())
            .collect();
        let feed = snapshot
            .feed_age_ms(now_millis())
            .map_or_else(|| "no frame yet".to_owned(), |age| format!("{age} ms old"));
        [
            format!("engine run: {}", switched(settings.engine_run)),
            format!("live trading: {}", switched(settings.live_trading)),
            format!("kill switch: {}", switched(settings.kill_switch)),
            format!("auto start: {}", switched(settings.engine_auto_start)),
            format!(
                "telegram: {}",
                if settings.telegram_master {
                    "master"
                } else {
                    "spectator"
                }
            ),
            format!(
                "open boxes: {} live, {} paper",
                snapshot.execution.live.open, snapshot.execution.paper.open
            ),
            format!(
                "deactivated: {}",
                if deactivated.is_empty() {
                    "none".to_owned()
                } else {
                    deactivated.join(", ")
                }
            ),
            format!("run state: {}", snapshot.watcher.run_state),
            format!("feed: {feed}"),
        ]
        .join("\n")
    }
}
