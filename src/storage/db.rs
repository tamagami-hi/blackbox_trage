use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::time::Duration;

use anyhow::{Context, Result};
use serde::Serialize;
use tokio_postgres::{Client, NoTls};

const URL_VARIABLE: &str = "DATABASE_URL";
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);

const MIGRATIONS: &[(&str, &str)] = &[
    ("0001_init", include_str!("../../migrations/0001_init.sql")),
    (
        "0002_execution",
        include_str!("../../migrations/0002_execution.sql"),
    ),
    (
        "0003_attempts",
        include_str!("../../migrations/0003_attempts.sql"),
    ),
    (
        "0004_records",
        include_str!("../../migrations/0004_records.sql"),
    ),
];

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Health {
    Disabled,
    Unreachable,
    Ready,
}

impl Health {
    const fn code(self) -> u8 {
        match self {
            Self::Disabled => 0,
            Self::Unreachable => 1,
            Self::Ready => 2,
        }
    }

    const fn from_code(code: u8) -> Self {
        match code {
            2 => Self::Ready,
            1 => Self::Unreachable,
            _ => Self::Disabled,
        }
    }

    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Disabled => "not configured",
            Self::Unreachable => "unreachable",
            Self::Ready => "ready",
        }
    }
}

#[derive(Debug)]
pub(crate) struct Database {
    url: Option<String>,
    health: Arc<AtomicU8>,
    migrated: Arc<AtomicBool>,
}

impl Database {
    pub(crate) fn from_env() -> Self {
        let url = std::env::var(URL_VARIABLE)
            .ok()
            .map(|value| value.trim().to_owned())
            .filter(|value| !value.is_empty());
        let health = if url.is_some() {
            Health::Unreachable
        } else {
            Health::Disabled
        };
        Self {
            url,
            health: Arc::new(AtomicU8::new(health.code())),
            migrated: Arc::new(AtomicBool::new(false)),
        }
    }

    pub(crate) fn health(&self) -> Health {
        Health::from_code(self.health.load(Ordering::Relaxed))
    }

    pub(crate) fn configured(&self) -> bool {
        self.url.is_some()
    }

    fn mark(&self, health: Health) {
        self.health.store(health.code(), Ordering::Relaxed);
    }

    pub(crate) async fn connect(&self) -> Result<Client> {
        let url = self
            .url
            .as_deref()
            .context("DATABASE_URL is not set, so storage is file-only")?;
        let connect = tokio_postgres::connect(url, NoTls);
        let (client, connection) = match tokio::time::timeout(CONNECT_TIMEOUT, connect).await {
            Ok(Ok(pair)) => pair,
            Ok(Err(error)) => {
                self.mark(Health::Unreachable);
                return Err(error).context("cannot connect to Postgres");
            }
            Err(_) => {
                self.mark(Health::Unreachable);
                anyhow::bail!("Postgres did not answer within five seconds");
            }
        };
        tokio::spawn(async move {
            if let Err(error) = connection.await {
                eprintln!("Postgres connection closed: {error}");
            }
        });
        Ok(client)
    }

    pub(crate) async fn ensure_schema(&self) -> Result<usize> {
        if self.url.is_none() || self.migrated.load(Ordering::Relaxed) {
            return Ok(0);
        }
        let applied = self.migrate().await?;
        self.migrated.store(true, Ordering::Relaxed);
        self.mark(Health::Ready);
        Ok(applied)
    }

    pub(crate) async fn migrate(&self) -> Result<usize> {
        let client = self.connect().await?;
        client
            .batch_execute(
                "CREATE TABLE IF NOT EXISTS schema_migration (\
                   id TEXT PRIMARY KEY, \
                   applied_at TIMESTAMPTZ NOT NULL DEFAULT now())",
            )
            .await
            .context("cannot create the migration table")?;

        let mut applied = 0;
        for (id, sql) in MIGRATIONS {
            let already = client
                .query_opt("SELECT 1 FROM schema_migration WHERE id = $1", &[id])
                .await
                .context("cannot read the migration table")?;
            if already.is_some() {
                continue;
            }
            client
                .batch_execute(sql)
                .await
                .with_context(|| format!("migration {id} failed"))?;
            client
                .execute("INSERT INTO schema_migration (id) VALUES ($1)", &[id])
                .await
                .with_context(|| format!("cannot record migration {id}"))?;
            applied += 1;
            println!("Applied migration {id}");
        }
        Ok(applied)
    }
}

#[cfg(test)]
#[path = "../../tests/storage/db.rs"]
mod tests;
