use std::collections::BTreeMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::Deserialize;
use time::OffsetDateTime;
use tokio_postgres::Client;

use super::broker;
use crate::market::clock;
use crate::storage::activity;
use crate::storage::drain::parse_day;

pub(crate) const RECENT_DAYS: i64 = 7;
pub(crate) const POSTBACKS: &str = "postback";
pub(crate) const PRUNED: [&str; 3] = ["activity_record", "pipeline_run", "limit_usage"];

const INSERT_BROKER: &str = "INSERT INTO broker_message (trading_day, channel, line, \
     received_at, origin, body) VALUES ($1, $2, $3, $4, $5, $6) \
     ON CONFLICT (trading_day, channel, line) DO NOTHING";

const INSERT_ACTIVITY: &str = "INSERT INTO activity_record (trading_day, line, happened_at, \
     severity, source, text) VALUES ($1, $2, $3, $4, $5, $6) \
     ON CONFLICT (trading_day, line) DO NOTHING";

const UPSERT_CHARGES: &str = "INSERT INTO charge_check (trading_day, checked_at, live_orders, \
     orders_compared, orders_waiting, heads, failure) VALUES ($1, $2, $3, $4, $5, $6, $7) \
     ON CONFLICT (trading_day) DO UPDATE SET checked_at = EXCLUDED.checked_at, \
     live_orders = EXCLUDED.live_orders, orders_compared = EXCLUDED.orders_compared, \
     orders_waiting = EXCLUDED.orders_waiting, heads = EXCLUDED.heads, \
     failure = EXCLUDED.failure";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Kind {
    Broker(&'static str),
    Activity,
    Charges,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Source {
    pub(crate) kind: Kind,
    pub(crate) day: String,
    pub(crate) path: PathBuf,
}

#[derive(Deserialize)]
struct BrokerLine {
    received_at_ms: i64,
    source: Option<String>,
    body: String,
}

#[derive(Deserialize)]
struct ChargeLine {
    checked_at_ms: i64,
    live_orders: usize,
    orders_compared: usize,
    orders_waiting: usize,
    heads: serde_json::Value,
    failure: Option<String>,
}

pub(crate) type Progress = BTreeMap<PathBuf, u64>;

pub(crate) fn charges_path(day: &str) -> PathBuf {
    broker::root().join(format!("charges-{day}.json"))
}

pub(crate) fn prune_statements() -> Vec<String> {
    PRUNED
        .iter()
        .map(|table| format!("DELETE FROM {table} WHERE trading_day < $1"))
        .collect()
}

pub(crate) fn sources(today: i64, execution: &Path, activity: &Path) -> Vec<Source> {
    let mut found = Vec::new();
    for back in 0..RECENT_DAYS {
        let day = clock::iso_date(today - back);
        for (kind, path) in [
            (
                Kind::Broker(POSTBACKS),
                execution.join(format!("postbacks-{day}.jsonl")),
            ),
            (
                Kind::Broker(broker::ORDER_STREAM),
                broker::file_of(execution, &day),
            ),
            (Kind::Activity, activity.join(format!("{day}.jsonl"))),
            (Kind::Charges, execution.join(format!("charges-{day}.json"))),
        ] {
            if path.exists() {
                found.push(Source {
                    kind,
                    day: day.clone(),
                    path,
                });
            }
        }
    }
    found
}

fn at(ms: i64) -> Result<OffsetDateTime> {
    OffsetDateTime::from_unix_timestamp_nanos(i128::from(ms) * 1_000_000)
        .context("a timestamp is out of range")
}

fn fingerprint(text: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    text.hash(&mut hasher);
    hasher.finish()
}

async fn put_line(
    client: &Client,
    source: &Source,
    day: time::Date,
    (line, text): (i64, &str),
) -> Result<u64> {
    match source.kind {
        Kind::Broker(channel) => {
            let read: BrokerLine =
                serde_json::from_str(text).context("a broker line is unreadable")?;
            client
                .execute(
                    INSERT_BROKER,
                    &[
                        &day,
                        &channel,
                        &line,
                        &at(read.received_at_ms)?,
                        &read.source,
                        &read.body,
                    ],
                )
                .await
                .context("cannot keep a broker message")
        }
        Kind::Activity => {
            let read: activity::Record =
                serde_json::from_str(text).context("an activity line is unreadable")?;
            let severity = serde_json::to_value(read.severity)?;
            client
                .execute(
                    INSERT_ACTIVITY,
                    &[
                        &day,
                        &line,
                        &at(read.at_ms)?,
                        &severity.as_str().unwrap_or_default(),
                        &read.source,
                        &read.text,
                    ],
                )
                .await
                .context("cannot keep an activity record")
        }
        Kind::Charges => Ok(0),
    }
}

async fn put_charges(client: &Client, day: time::Date, text: &str) -> Result<u64> {
    let check: ChargeLine = serde_json::from_str(text).context("the charge check is unreadable")?;
    let count = |value: usize| i32::try_from(value).unwrap_or(i32::MAX);
    client
        .execute(
            UPSERT_CHARGES,
            &[
                &day,
                &at(check.checked_at_ms)?,
                &count(check.live_orders),
                &count(check.orders_compared),
                &count(check.orders_waiting),
                &serde_json::to_string(&check.heads)?,
                &check.failure,
            ],
        )
        .await
        .context("cannot keep the charge check")
}

pub(crate) async fn project(
    client: &Client,
    source: &Source,
    progress: &mut Progress,
) -> Result<u64> {
    let text = tokio::fs::read_to_string(&source.path)
        .await
        .with_context(|| format!("cannot read {}", source.path.display()))?;
    let day = parse_day(&source.day)?;
    let done = progress.get(&source.path).copied().unwrap_or(0);
    if source.kind == Kind::Charges {
        let seen = fingerprint(&text);
        if done == seen {
            return Ok(0);
        }
        let written = put_charges(client, day, &text).await?;
        progress.insert(source.path.clone(), seen);
        return Ok(written);
    }
    let complete: Vec<&str> = text
        .split_inclusive('\n')
        .filter(|line| line.ends_with('\n'))
        .collect();
    let mut written = 0;
    for (at, line) in complete
        .iter()
        .enumerate()
        .skip(usize::try_from(done).unwrap_or(0))
    {
        let number = i64::try_from(at).unwrap_or(i64::MAX);
        match put_line(client, source, day, (number, line.trim_end())).await {
            Ok(rows) => written += rows,
            Err(error) if error.downcast_ref::<tokio_postgres::Error>().is_none() => {
                eprintln!(
                    "{} line {number} was skipped: {error:#}",
                    source.path.display()
                );
            }
            Err(error) => return Err(error),
        }
        progress.insert(source.path.clone(), number.unsigned_abs() + 1);
    }
    Ok(written)
}

pub(crate) async fn prune(client: &Client, today: i64) -> Result<u64> {
    let cutoff = parse_day(&clock::iso_date(today - RECENT_DAYS + 1))?;
    let mut removed = 0;
    for statement in prune_statements() {
        removed += client
            .execute(statement.as_str(), &[&cutoff])
            .await
            .with_context(|| format!("cannot prune: {statement}"))?;
    }
    Ok(removed)
}

#[cfg(test)]
#[path = "../../tests/collector/records.rs"]
mod tests;
