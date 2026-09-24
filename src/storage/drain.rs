use anyhow::{Context, Result};

use super::db::Database;
use crate::metrics::limits::LimitsView;
use crate::pipeline::Pipeline;

pub(crate) struct Drained {
    pub(crate) stages: usize,
    pub(crate) limits: usize,
}

pub(crate) async fn drain(
    database: &Database,
    trading_day: &str,
    pipeline: &Pipeline,
    limits: &LimitsView,
) -> Result<Drained> {
    let client = database.connect().await?;
    let day = parse_day(trading_day)?;

    let mut stages = 0;
    for stage in &pipeline.stages {
        let status = serde_json::to_string(&stage.status)
            .context("cannot encode a stage status")?
            .trim_matches('"')
            .to_owned();
        client
            .execute(
                "INSERT INTO pipeline_run \
                   (trading_day, stage, status, attempts, duration_ms, detail) \
                 VALUES ($1, $2, $3, $4, $5, $6) \
                 ON CONFLICT (trading_day, stage) DO UPDATE SET \
                   status = EXCLUDED.status, attempts = EXCLUDED.attempts, \
                   duration_ms = EXCLUDED.duration_ms, detail = EXCLUDED.detail, \
                   recorded_at = now()",
                &[
                    &day,
                    &stage.label,
                    &status,
                    &i32::try_from(stage.attempts).unwrap_or(i32::MAX),
                    &stage.duration_ms,
                    &stage.detail,
                ],
            )
            .await
            .context("cannot record a pipeline stage")?;
        stages += 1;
    }

    let mut recorded = 0;
    for row in &limits.rows {
        let Some(used) = row.used.value else {
            continue;
        };
        client
            .execute(
                "INSERT INTO limit_usage (trading_day, limit_key, used, cap) \
                 VALUES ($1, $2, $3, $4) \
                 ON CONFLICT (trading_day, limit_key) DO UPDATE SET \
                   used = EXCLUDED.used, cap = EXCLUDED.cap, recorded_at = now()",
                &[
                    &day,
                    &row.key,
                    &i64::try_from(used).unwrap_or(i64::MAX),
                    &i64::try_from(row.cap).unwrap_or(i64::MAX),
                ],
            )
            .await
            .context("cannot record a limit usage row")?;
        recorded += 1;
    }

    Ok(Drained {
        stages,
        limits: recorded,
    })
}

pub(crate) fn parse_day(trading_day: &str) -> Result<time::Date> {
    let (year, month, day) = crate::market::clock::parse_iso_date(trading_day)?;
    let month = u8::try_from(month).context("month out of range")?;
    let month = time::Month::try_from(month).context("month out of range")?;
    time::Date::from_calendar_date(
        i32::try_from(year).context("year out of range")?,
        month,
        u8::try_from(day).context("day out of range")?,
    )
    .context("not a real calendar date")
}

#[cfg(test)]
#[path = "../../tests/storage/drain.rs"]
mod tests;
