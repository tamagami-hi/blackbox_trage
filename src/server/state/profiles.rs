use crate::control::profiles::Profile;
use crate::control::revisions::{self, Profiles, Refused};
use crate::control::{self, Settings, Switch, SwitchView};

use super::now_millis;
use super::views::{EventKind, ProfilesView};
use super::{EngineState, environment};

impl EngineState {
    pub(crate) async fn active_profile(&self) -> Option<Profile> {
        self.sender.borrow().profiles.active_profile()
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
        self.persist_profiles(profiles).await.map(|()| applied)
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
            snapshot.profiles_view = ProfilesView {
                names: profiles.names(),
                active_name: profiles.active_name.clone(),
                active_revision: profiles.active.map(|active| active.revision),
                saved_revision: profiles
                    .active_name
                    .as_ref()
                    .and_then(|name| profiles.saved_revision(name)),
                applied_at_ms: profiles.active.map(|active| active.applied_at_ms),
            };
            snapshot.profiles = profiles.clone();
        });
        Ok(())
    }

    pub(crate) async fn switch_set(
        &self,
        switch: Switch,
        value: bool,
    ) -> Result<SwitchView, String> {
        let market = self.market_state();
        let environment = environment(market, self.static_ip_permits_placement());
        let settings = self.sender.borrow().settings;
        if let Some(reason) = control::refusal(switch, &settings, &environment, value) {
            return Err(reason);
        }

        let mut updated = settings;
        updated.set(switch, value);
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
        if settings.engine_run == value {
            self.publish_authority();
            return;
        }
        let mut updated = settings;
        updated.set(Switch::EngineRun, value);
        let announcement = format!(
            "the engine was {} {why}",
            if value { "started" } else { "stopped" }
        );
        if let Err(error) = self.persist(updated, announcement).await {
            eprintln!("the engine run switch could not be written: {error}");
        }
    }

    async fn persist(&self, updated: Settings, announcement: String) -> Result<(), String> {
        let persisted =
            tokio::task::spawn_blocking(move || control::save(&control::path(), &updated)).await;
        match persisted {
            Ok(Ok(())) => {}
            Ok(Err(error)) => return Err(format!("could not persist the setting: {error:#}")),
            Err(error) => return Err(format!("the settings write task failed: {error}")),
        }
        crate::telegram::set_outbound_enabled(updated.telegram_updates);

        self.update(move |snapshot, now| {
            snapshot.settings = updated;
            snapshot.record(EventKind::Login, announcement.clone(), now);
        });
        self.publish_authority();
        self.control_signal.notify_one();
        Ok(())
    }

    pub(crate) async fn wait_for_control_change(&self) {
        self.control_signal.notified().await;
    }
}
