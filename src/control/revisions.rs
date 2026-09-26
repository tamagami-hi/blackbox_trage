use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use super::profiles::{Invalid, Profile, validate, validate_name};

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct Revision {
    pub(crate) revision: u64,
    pub(crate) saved_at_ms: i64,
    pub(crate) profile: Profile,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct Active {
    pub(crate) revision: u64,
    pub(crate) applied_at_ms: i64,
    #[serde(default)]
    pub(crate) budget_since_ms: Option<i64>,
}

impl Active {
    pub(crate) fn budget_since(self) -> i64 {
        self.budget_since_ms.unwrap_or(self.applied_at_ms)
    }
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub(crate) struct Profiles {
    #[serde(default)]
    pub(crate) saved: BTreeMap<String, Vec<Revision>>,
    #[serde(default)]
    pub(crate) active_name: Option<String>,
    #[serde(default)]
    pub(crate) active: Option<Active>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Refused {
    Invalid(Invalid),
    UnknownProfile(String),
    UnknownRevision {
        name: String,
        revision: u64,
    },
    RevisionConflict {
        expected: Option<u64>,
        actual: Option<u64>,
    },
    NotPersisted(String),
}

impl Refused {
    pub(crate) fn detail(&self) -> String {
        match self {
            Self::Invalid(invalid) => invalid.detail(),
            Self::UnknownProfile(name) => format!("no profile named {name}"),
            Self::UnknownRevision { name, revision } => {
                format!("profile {name} has no revision {revision}")
            }
            Self::NotPersisted(error) => format!("the profile was not persisted: {error}"),
            Self::RevisionConflict { expected, actual } => format!(
                "the active revision is {} and not the expected {}",
                actual.map_or_else(|| "none".to_owned(), |value| value.to_string()),
                expected.map_or_else(|| "none".to_owned(), |value| value.to_string())
            ),
        }
    }
}

impl Profiles {
    pub(crate) fn save(
        &mut self,
        name: &str,
        profile: Profile,
        now_ms: i64,
    ) -> Result<u64, Refused> {
        validate_name(name).map_err(Refused::Invalid)?;
        validate(&profile).map_err(Refused::Invalid)?;

        let history = self.saved.entry(name.trim().to_owned()).or_default();
        let revision = history.last().map_or(1, |last| last.revision + 1);
        history.push(Revision {
            revision,
            saved_at_ms: now_ms,
            profile,
        });
        Ok(revision)
    }

    pub(crate) fn apply(
        &mut self,
        name: &str,
        revision: u64,
        expected_active: Option<u64>,
        now_ms: i64,
    ) -> Result<Profile, Refused> {
        let held = self.active.map(|active| active.revision);
        if held != expected_active {
            return Err(Refused::RevisionConflict {
                expected: expected_active,
                actual: held,
            });
        }
        let history = self
            .saved
            .get(name.trim())
            .ok_or_else(|| Refused::UnknownProfile(name.trim().to_owned()))?;
        let found = history
            .iter()
            .find(|candidate| candidate.revision == revision)
            .ok_or_else(|| Refused::UnknownRevision {
                name: name.trim().to_owned(),
                revision,
            })?;
        validate(&found.profile).map_err(Refused::Invalid)?;
        let profile = found.profile;
        let budget_since_ms = match (self.active_profile(), self.active) {
            (Some(before), Some(active))
                if before.margin.entered_budget_paise == profile.margin.entered_budget_paise
                    && before.margin.authoritative_source
                        == profile.margin.authoritative_source =>
            {
                active.budget_since()
            }
            _ => now_ms,
        };

        self.active_name = Some(name.trim().to_owned());
        self.active = Some(Active {
            revision,
            applied_at_ms: now_ms,
            budget_since_ms: Some(budget_since_ms),
        });
        Ok(profile)
    }

    pub(crate) fn latest(&self, name: &str) -> Option<&Revision> {
        self.saved.get(name.trim())?.last()
    }

    pub(crate) fn budget_since_ms(&self) -> Option<i64> {
        self.active.map(Active::budget_since)
    }

    pub(crate) fn active_revision(&self) -> Option<u64> {
        self.active.map(|active| active.revision)
    }

    pub(crate) fn active_profile(&self) -> Option<Profile> {
        let name = self.active_name.as_ref()?;
        let active = self.active?;
        self.saved
            .get(name)?
            .iter()
            .find(|candidate| candidate.revision == active.revision)
            .map(|found| found.profile)
    }

    pub(crate) fn refuse_invalid_active(&mut self) -> Option<String> {
        let name = self.active_name.clone()?;
        let active = self.active?;
        let problem = match self.saved.get(&name).and_then(|history| {
            history
                .iter()
                .find(|found| found.revision == active.revision)
        }) {
            None => "that revision is not among the saved ones".to_owned(),
            Some(found) => validate(&found.profile).err()?.detail(),
        };
        self.active_name = None;
        self.active = None;
        Some(format!(
            "the active profile {name} revision {} is not applied: {problem}",
            active.revision
        ))
    }

    pub(crate) fn names(&self) -> Vec<String> {
        self.saved.keys().cloned().collect()
    }

    pub(crate) fn last_used(&self) -> Option<String> {
        if let Some(active) = self
            .active_name
            .as_ref()
            .filter(|name| self.saved.contains_key(*name))
        {
            return Some(active.clone());
        }
        self.saved
            .iter()
            .filter_map(|(name, history)| history.last().map(|latest| (latest.saved_at_ms, name)))
            .max()
            .map(|(_, name)| name.clone())
    }

    pub(crate) fn saved_revision(&self, name: &str) -> Option<u64> {
        self.latest(name).map(|latest| latest.revision)
    }
}

const PROFILES_FILE: &str = "data/profiles.json";
const LEGACY_PROFILES_FILE: &str = "profiles.json";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Carried {
    Nothing,
    Moved,
    LeftBeside,
}

pub(crate) fn path() -> PathBuf {
    crate::config::data_path(PROFILES_FILE)
}

pub(crate) fn legacy_path() -> PathBuf {
    crate::config::data_path(LEGACY_PROFILES_FILE)
}

pub(crate) fn carry_legacy(legacy: &Path, current: &Path) -> Result<Carried> {
    if !legacy.exists() {
        return Ok(Carried::Nothing);
    }
    if current.exists() {
        return Ok(Carried::LeftBeside);
    }
    let bytes =
        std::fs::read(legacy).with_context(|| format!("Failed to read {}", legacy.display()))?;
    write_atomically(current, &bytes)?;
    std::fs::remove_file(legacy)
        .with_context(|| format!("Failed to remove {}", legacy.display()))?;
    Ok(Carried::Moved)
}

pub(crate) fn load(path: &Path) -> Profiles {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

pub(crate) fn store(path: &Path, profiles: &Profiles) -> Result<()> {
    let bytes =
        serde_json::to_vec_pretty(profiles).context("Failed to serialise the saved profiles")?;
    write_atomically(path, &bytes)
}

fn write_atomically(path: &Path, bytes: &[u8]) -> Result<()> {
    let parent = path
        .parent()
        .context("the profiles path has no directory")?;
    std::fs::create_dir_all(parent)
        .with_context(|| format!("Failed to create {}", parent.display()))?;
    let mut temporary = tempfile::NamedTempFile::new_in(parent)
        .with_context(|| format!("Failed to create a temporary file in {}", parent.display()))?;
    temporary
        .write_all(bytes)
        .context("Failed to write the saved profiles")?;
    temporary
        .as_file()
        .sync_all()
        .context("Failed to flush the saved profiles")?;
    temporary.persist(path).map_err(|_| {
        anyhow::anyhow!("Failed to move the saved profiles into {}", path.display())
    })?;
    Ok(())
}

#[cfg(test)]
#[path = "../../tests/control/revisions.rs"]
mod tests;
