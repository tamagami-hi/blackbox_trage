use std::time::Duration;

use anyhow::{Context, Result, anyhow};

use super::broker;
use super::outbox::{self, Cursor, Notice};
use super::projection::{self, day_start_ms};
use super::records::{self, Progress};
use super::store;
use crate::box_arbitrage::execution::book::Book;
use crate::box_arbitrage::execution::journal::{self, replay};
use crate::box_arbitrage::execution::records::Record;
use crate::market::{clock, session};
use crate::server::engine::maintenance::prune_daily_data;
use crate::server::state::collector::{CollectorRun, Projected};
use crate::server::state::{EngineState, EventKind};
use crate::storage::activity;
use crate::storage::retention;
use crate::telegram::Channel;
use crate::telegram::notify::outbound_enabled;

const PERIOD: Duration = Duration::from_secs(30);
const SETTLE: Duration = Duration::from_secs(2);
const RECENT_DAYS: usize = 30;

struct Day {
    records: Vec<Record>,
    book: Book,
    opened_ms: i64,
}

fn read(day: &str) -> Result<Option<Day>> {
    let path = journal::journal_path(day);
    let bytes = match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => {
            return Err(error).with_context(|| format!("cannot read {}", path.display()));
        }
    };
    let replayed = replay(&bytes).map_err(|damage| anyhow!("{}", damage.describe()))?;
    let book = Book::replay(&replayed.records)
        .map_err(|refusal| anyhow!("the journal does not reduce: {}", refusal.describe()))?;
    Ok(Some(Day {
        records: replayed.records,
        book,
        opened_ms: day_start_ms(day)?,
    }))
}

fn lines(day: &str) -> u64 {
    std::fs::read(journal::journal_path(day))
        .map(|bytes| bytes.iter().filter(|byte| **byte == b'\n').count() as u64)
        .unwrap_or(0)
}

pub(crate) const fn stale(written: u64, notified: u64, projected: u64, database: bool) -> bool {
    notified < written || (database && projected < written)
}

fn behind(day: &str, database: bool) -> bool {
    stale(
        lines(day),
        outbox::read_cursor(Cursor::Notified, day).unwrap_or(0),
        outbox::read_cursor(Cursor::Projected, day).unwrap_or(0),
        database,
    )
}

fn pending_days(today: &str, database: bool) -> Vec<String> {
    let path = journal::journal_path(today);
    let Some(directory) = path.parent() else {
        return vec![today.to_owned()];
    };
    let mut days: Vec<String> = retention::stamped_days(directory, "execution-", ".jsonl")
        .into_iter()
        .filter(|day| day.as_str() <= today)
        .take(RECENT_DAYS)
        .filter(|day| day == today || behind(day, database))
        .collect();
    days.reverse();
    days
}

async fn deliver(
    day: &str,
    notices: Vec<Notice>,
    after: u64,
    last: u64,
) -> (u64, u64, Option<String>) {
    let mut cursor = after;
    let mut sent = 0;
    if let Some(channel) = Channel::from_env().filter(|_| outbound_enabled()) {
        for (notice, count) in outbox::batches(notices) {
            if let Err(error) = channel.send(&notice.text).await {
                return (cursor, sent, Some(format!("{error:#}")));
            }
            sent += count;
            match outbox::write_cursor(Cursor::Notified, day, notice.seq) {
                Ok(()) => cursor = notice.seq,
                Err(error) => return (cursor, sent, Some(format!("{error:#}"))),
            }
        }
    }
    if last == cursor {
        return (cursor, sent, None);
    }
    match outbox::write_cursor(Cursor::Notified, day, last) {
        Ok(()) => (last, sent, None),
        Err(error) => (cursor, sent, Some(format!("{error:#}"))),
    }
}

async fn project(engine: &EngineState, day: &str, read: &Day) -> Projected {
    let database = engine.database();
    if !database.configured() {
        return Projected::Disabled;
    }
    let written = async {
        database.ensure_schema().await?;
        let rows = projection::project(day, &read.records, &read.book)?;
        let mut client = database.connect().await?;
        let written = store::write(&mut client, &rows).await?;
        let last = read.records.last().map_or(0, |record| record.seq);
        outbox::write_cursor(Cursor::Projected, day, last)?;
        Ok::<_, anyhow::Error>(written)
    }
    .await;
    match written {
        Ok(written) => Projected::Written {
            records: read.records.len(),
            rows: written.rows(),
        },
        Err(error) => Projected::Failed(format!("{error:#}")),
    }
}

async fn notify(day: &str, read: &Day) -> (u64, u64, Option<String>) {
    match outbox::read_cursor(Cursor::Notified, day) {
        Ok(after) => {
            let last = read
                .records
                .last()
                .map_or(after, |record| record.seq.max(after));
            let notices = outbox::pending(&read.records, &read.book, after, read.opened_ms);
            deliver(day, notices, after, last).await
        }
        Err(error) => (0, 0, Some(format!("{error:#}"))),
    }
}

fn failed(day: &str, detail: String) -> CollectorRun {
    CollectorRun {
        day: day.to_owned(),
        journal_records: 0,
        projected: Projected::Failed(detail),
        notified_seq: 0,
        notices_sent: 0,
        notice_error: None,
    }
}

pub(crate) async fn collect(engine: &EngineState, day: &str) {
    let owned = day.to_owned();
    let read = match tokio::task::spawn_blocking(move || read(&owned)).await {
        Ok(Ok(Some(read))) => read,
        Ok(Ok(None)) => return,
        Ok(Err(error)) => return engine.collector_ran(failed(day, format!("{error:#}"))),
        Err(error) => {
            return engine.collector_ran(failed(day, format!("the read did not finish: {error}")));
        }
    };
    let (notified_seq, notices_sent, notice_error) = notify(day, &read).await;
    let projected = project(engine, day, &read).await;
    engine.collector_ran(CollectorRun {
        day: day.to_owned(),
        journal_records: read.records.len(),
        projected,
        notified_seq,
        notices_sent,
        notice_error,
    });
}

async fn records(engine: &EngineState, progress: &mut Progress, housekeeping: Option<i64>) {
    let database = engine.database();
    if !database.configured() {
        return;
    }
    let today = clock::ist_day_number(clock::now_seconds());
    let kept = async {
        database.ensure_schema().await?;
        let client = database.connect().await?;
        let listed = records::sources(today, &broker::root(), &activity::root());
        progress.retain(|path, _| listed.iter().any(|source| &source.path == path));
        for source in &listed {
            records::project(&client, source, progress).await?;
        }
        let removed = match housekeeping {
            Some(day) => records::prune(&client, day).await?,
            None => 0,
        };
        Ok::<_, anyhow::Error>(removed)
    }
    .await;
    match kept {
        Ok(0) => {}
        Ok(removed) => engine.note(
            EventKind::Catalog,
            format!("pruned {removed} row(s) older than seven days from PostgreSQL"),
        ),
        Err(error) => eprintln!("the records could not reach PostgreSQL: {error:#}"),
    }
}

async fn housekeep(engine: &EngineState, done: &mut Option<i64>) -> Option<i64> {
    let now = clock::now_seconds();
    let today = clock::ist_day_number(now);
    if !session::after_hours(now) || *done == Some(today) {
        return None;
    }
    *done = Some(today);
    prune_daily_data(engine).await;
    engine.journal_sweep();
    Some(today)
}

async fn sweep(engine: &EngineState) {
    let Ok(today) = crate::market::ist_today() else {
        return;
    };
    let database = engine.database().configured();
    let days = match tokio::task::spawn_blocking(move || pending_days(&today, database)).await {
        Ok(days) => days,
        Err(error) => {
            eprintln!("the collector could not list journal days: {error}");
            return;
        }
    };
    for day in days {
        collect(engine, &day).await;
    }
}

pub(crate) async fn run(engine: EngineState) {
    let mut progress = Progress::new();
    let mut housekept = None;
    loop {
        sweep(&engine).await;
        let housekeeping = housekeep(&engine, &mut housekept).await;
        records(&engine, &mut progress, housekeeping).await;
        tokio::select! {
            () = engine.wait_for_execution_change() => {}
            () = tokio::time::sleep(PERIOD) => {}
        }
        tokio::time::sleep(SETTLE).await;
    }
}

#[cfg(test)]
#[path = "../../tests/collector/task.rs"]
mod tests;
