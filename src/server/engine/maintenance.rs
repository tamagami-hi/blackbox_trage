use crate::market::clock;
use crate::server::state::{EngineState, EventKind};
use crate::storage::db::Health;
use crate::storage::retention;

pub(super) async fn ensure_schema(engine: &EngineState) {
    let database = engine.database();
    if !database.configured() || database.health() == Health::Ready {
        return;
    }
    match database.ensure_schema().await {
        Ok(0) => {}
        Ok(applied) => {
            println!("Postgres reached; schema updated, {applied} migration(s) applied.");
            engine.note(
                EventKind::Phase,
                format!("Postgres reached and migrated, {applied} migration(s) applied"),
            );
        }
        Err(error) => eprintln!("Postgres still unreachable, staying file-only: {error:#}"),
    }
}

pub(super) async fn drain_day(engine: &EngineState, trading_day: &str) {
    let snapshot = engine.snapshot();
    let Some(metrics) = snapshot.metrics.as_ref() else {
        return;
    };
    if let Err(error) = engine.database().ensure_schema().await {
        eprintln!(
            "Cannot drain {trading_day}: the schema is not in place; \
             the files remain on disk: {error:#}"
        );
        return;
    }
    match crate::storage::drain::drain(
        engine.database(),
        trading_day,
        &snapshot.pipeline,
        &metrics.limits,
    )
    .await
    {
        Ok(drained) => println!(
            "Drained {} to Postgres: {} stage row(s), {} limit row(s).",
            trading_day, drained.stages, drained.limits
        ),
        Err(error) => eprintln!(
            "Could not drain {trading_day} to Postgres; the files remain on disk: {error:#}"
        ),
    }
}

const DAILY_DATA: [(&str, &str, &str, i64); 5] = [
    ("data/instruments", "", ".csv", 7),
    ("data/subscriptions", "", ".json", 7),
    ("data/execution", "postbacks-", ".jsonl", 7),
    ("data/execution", "order-updates-", ".jsonl", 7),
    ("data/execution", "charges-", ".json", 7),
];

pub(crate) async fn prune_daily_data(engine: &EngineState) {
    let now = clock::now_seconds();
    let outcome = tokio::task::spawn_blocking(move || {
        let mut swept = Vec::new();
        for (directory, prefix, suffix, keep_days) in DAILY_DATA {
            let root = crate::config::data_path(directory);
            match retention::sweep(&root, prefix, suffix, keep_days, now) {
                Ok(days) if days.is_empty() => {}
                Ok(days) => swept.push((directory, keep_days, days)),
                Err(error) => eprintln!("retention sweep of {directory} failed: {error:#}"),
            }
        }
        swept
    })
    .await;

    let swept = match outcome {
        Ok(swept) => swept,
        Err(error) => {
            eprintln!("the retention sweep task failed: {error}");
            return;
        }
    };

    for (directory, keep_days, days) in swept {
        let detail = format!(
            "pruned {} day(s) from {directory} beyond the {keep_days}-day window: {}",
            days.len(),
            days.join(", ")
        );
        println!("{detail}");
        engine.note(EventKind::Catalog, detail);
    }
}
