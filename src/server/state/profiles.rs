use crate::control::profiles::Profile;
use crate::control::revisions::{self, Profiles, Refused};
use crate::control::{self, Algorithm, Settings, Switch, SwitchView};

use crate::market::clock;
use crate::telegram::{Notice, Topic};

use super::profile_views::ProfilesView;
use super::views::EventKind;
use super::{EngineState, environment};
use super::{PROFILE, VERSION, now_millis};

impl EngineState {
    pub(crate) async fn active_profile(&self) -> Option<Profile> {
        self.sender.borrow().profiles.active_profile()
    }

    pub(crate) async fn budget_since_ms(&self) -> Option<i64> {
        self.sender.borrow().profiles.budget_since_ms()
    }

    pub(crate) async fn active_revision(&self) -> Option<u64> {
        self.sender.borrow().profiles.active_revision()
    }

    pub(crate) async fn profile_save(
        &self,
        name: String,
        profile: Profile,
    ) -> Result<u64, Refused> {
        let mut profiles = self.sender.borrow().profiles.clone();
        let now_ms = now_millis();
        let revision = profiles.save(&name, profile, now_ms)?;
        self.persist_profiles(profiles).await.map(|()| revision)
    }

    pub(crate) async fn profile_apply(
        &self,
        name: String,
        revision: u64,
        expected_active: Option<u64>,
    ) -> Result<Profile, Refused> {
        let mut profiles = self.sender.borrow().profiles.clone();
        let now_ms = now_millis();
        let applied = profiles.apply(&name, revision, expected_active, now_ms)?;
        self.persist_profiles(profiles).await?;
        self.profile_signal.notify_one();
        self.refresh_order_stream_tail().await;
        Notice::info(
            Topic::Control,
            format!("profile {name} r{revision} is applied"),
        )
        .next("the Watcher restarts on it")
        .send();
        Ok(applied)
    }

    pub(crate) fn profile_catalogue(&self) -> Vec<serde_json::Value> {
        let held = self.sender.borrow();
        held.profiles
            .saved
            .iter()
            .map(|(name, history)| {
                serde_json::json!({
                    "name": name,
                    "revisions": history.iter().map(|entry| entry.revision).collect::<Vec<_>>(),
                    "latest": history.last().map(|entry| entry.revision),
                    "active": held
                        .profiles
                        .active_name
                        .as_deref()
                        .is_some_and(|active| active == name.as_str()),
                })
            })
            .collect()
    }

    pub(crate) fn profile_saved(&self, name: &str) -> Option<Profile> {
        self.sender
            .borrow()
            .profiles
            .latest(name)
            .map(|latest| latest.profile)
    }

    async fn persist_profiles(&self, profiles: Profiles) -> Result<(), Refused> {
        let stored = profiles.clone();
        let written =
            tokio::task::spawn_blocking(move || revisions::store(&revisions::path(), &stored))
                .await;
        match written {
            Ok(Ok(())) => {}
            Ok(Err(error)) => {
                return Err(Refused::NotPersisted(format!("{error:#}")));
            }
            Err(error) => {
                return Err(Refused::NotPersisted(format!("{error}")));
            }
        }
        self.update(move |snapshot, _| {
            snapshot.profiles_view = ProfilesView::of(&profiles);
            snapshot.profiles = profiles.clone();
        });
        Ok(())
    }

    pub(crate) async fn switch_set(
        &self,
        switch: Switch,
        value: bool,
    ) -> Result<SwitchView, String> {
        let environment = environment();
        let settings = self.sender.borrow().settings;
        if let Some(reason) = control::refusal(switch, &environment, value) {
            return Err(reason);
        }
        if let Some(reason) = control::deactivation_refusal(&settings, switch, value) {
            return Err(reason);
        }

        let updated = settings.switched(switch, value, today());
        self.persist(
            updated,
            format!(
                "{} switched {}",
                switch.label(),
                if value { "on" } else { "off" }
            ),
        )
        .await?;

        let view = control::view(&updated, &environment)
            .into_iter()
            .find(|entry| entry.key == switch.key())
            .ok_or_else(|| "unknown switch".to_owned())?;
        Ok(view)
    }

    pub(crate) async fn engine_run_set(&self, value: bool, why: &str) {
        let settings = self.sender.borrow().settings;
        if let Some(reason) = control::deactivation_refusal(&settings, Switch::EngineRun, value) {
            self.note(
                EventKind::Problem,
                format!("the engine was not started {why}: {reason}"),
            );
            return;
        }
        let updated = settings.switched(Switch::EngineRun, value, today());
        if updated == settings {
            self.publish_authority();
            return;
        }
        let announcement = format!(
            "the engine was {} {why}",
            if value { "started" } else { "stopped" }
        );
        if let Err(error) = self.persist(updated, announcement).await {
            eprintln!("the engine run switch could not be written: {error}");
        }
    }

    pub(crate) fn announce_start(&self) {
        let (settings, active) = {
            let held = self.sender.borrow();
            let active = held
                .profiles
                .active_name
                .clone()
                .zip(held.profiles.active_revision());
            (held.settings, active)
        };
        let switched = |on: bool| if on { "on" } else { "off" };
        Notice::info(Topic::Engine, "the engine started")
            .fact("version", format!("{VERSION} {PROFILE}"))
            .fact("engine run", switched(settings.engine_run))
            .fact("auto start", switched(settings.engine_auto_start))
            .fact("kill switch", switched(settings.kill_switch))
            .fact("live trading", switched(settings.live_trading))
            .fact("dhan token", "fetched from the broker login service")
            .fact(
                Algorithm::BoxArbitrage.label(),
                super::algorithm_line(&settings, Algorithm::BoxArbitrage),
            )
            .fact(
                "profile",
                active.map_or_else(
                    || "none applied, so nothing is evaluated".to_owned(),
                    |(name, revision)| format!("{name} r{revision}"),
                ),
            )
            .send();
        self.report_token_configuration(crate::dhan::token::configuration_problems());
        for algorithm in control::ALGORITHMS {
            self.note(
                EventKind::Execution,
                format!(
                    "{} is {} at start-up",
                    algorithm.label(),
                    super::algorithm_line(&settings, algorithm)
                ),
            );
        }
    }

    pub(super) fn report_token_configuration(&self, problems: Vec<String>) {
        if problems.is_empty() {
            return;
        }
        let detail = problems.join("; ");
        eprintln!("The Dhan token cannot be fetched: {detail}");
        self.stage_failed(crate::pipeline::Stage::TokenFetch, detail.clone());
        Notice::problem(
            Topic::Token,
            "the Dhan token cannot be fetched: its configuration in .env is incomplete",
        )
        .error(detail)
        .next("fix these in .env and restart the engine; no token is fetched until then")
        .send();
    }

    pub(crate) async fn settle_carried_run(&self) {
        let settings = self.sender.borrow().settings;
        if let Some(day) = settings
            .engine_run_day
            .filter(|_| settings.run_carried(today()))
        {
            self.engine_run_set(
                false,
                &format!(
                    "because it was switched on for the {} session and the engine switch is \
                     never carried into the next one",
                    clock::iso_date(day)
                ),
            )
            .await;
        }
    }

    #[cfg(test)]
    pub(crate) fn switch_in_memory(&self, switch: Switch, value: bool) {
        self.update(move |snapshot, _| snapshot.settings.set(switch, value));
        self.control_signal.notify_one();
    }

    #[cfg(test)]
    pub(crate) fn algorithms_in_memory(&self, algorithms: control::algorithms::Algorithms) {
        self.update(move |snapshot, _| snapshot.settings.algorithms = algorithms);
        self.publish_authority();
    }

    pub(super) async fn persist(
        &self,
        updated: Settings,
        announcement: String,
    ) -> Result<(), String> {
        let persisted =
            tokio::task::spawn_blocking(move || control::save(&control::path(), &updated)).await;
        match persisted {
            Ok(Ok(())) => {}
            Ok(Err(error)) => return Err(format!("could not persist the setting: {error:#}")),
            Err(error) => return Err(format!("the settings write task failed: {error}")),
        }
        crate::telegram::set_outbound_enabled(updated.telegram_updates);
        let previous = self.sender.borrow().settings;
        let engaged = updated.kill_switch && !previous.kill_switch;
        if engaged {
            Notice::problem(Topic::Control, announcement.clone())
                .next(
                    "every command is refused; live exposure is closed first, at limits priced on Dhan's quote, and the \
                     engine halts once nothing live is open",
                )
                .send();
        } else if let Some(algorithm) = control::ALGORITHMS
            .into_iter()
            .find(|algorithm| updated.live_for(*algorithm) && !previous.live_for(*algorithm))
        {
            Notice::problem(
                Topic::Control,
                format!(
                    "{} IS LIVE: its new entries now place real orders with Dhan",
                    algorithm.label().to_uppercase()
                ),
            )
            .next(
                "turn Live Trading off, or select paper on its card, to send new entries to \
                 paper; a box opened live is still worked and closed on the broker",
            )
            .send();
        } else if let Some(algorithm) = control::ALGORITHMS
            .into_iter()
            .find(|algorithm| previous.live_for(*algorithm) && !updated.live_for(*algorithm))
        {
            Notice::info(
                Topic::Control,
                format!(
                    "{} is on paper: its new entries trade on paper from now",
                    algorithm.label()
                ),
            )
            .next("every box opened live is still worked and closed on Dhan")
            .send();
        } else if updated.live_trading && !previous.live_trading {
            Notice::info(
                Topic::Control,
                "live trading on, but no algorithm's mode is live, so every entry stays on paper",
            )
            .next("select live on an algorithm's card to trade it live")
            .send();
        } else {
            Notice::info(Topic::Control, announcement.clone()).send();
        }

        self.update(move |snapshot, now| {
            snapshot.settings = updated;
            snapshot.record(EventKind::Token, announcement.clone(), now);
        });
        self.publish_authority();
        self.control_signal.notify_one();
        Ok(())
    }

    pub(crate) async fn wait_for_profile_applied(&self) {
        self.profile_signal.notified().await;
    }

    pub(crate) async fn wait_for_control_change(&self) {
        self.control_signal.notified().await;
    }
}

fn today() -> i64 {
    clock::ist_day_number(clock::now_seconds())
}

#[cfg(test)]
#[path = "../../../tests/server/state/profiles.rs"]
mod tests;
