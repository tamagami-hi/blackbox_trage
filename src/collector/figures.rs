use anyhow::{Context, Result, anyhow};
use time::OffsetDateTime;
use tokio_postgres::Transaction;

use crate::box_arbitrage::execution::boxes::BoxRecord;
use crate::box_arbitrage::execution::records::{BoxPhase, Event, Record};
use crate::common::depth::Side;
use crate::storage::drain::parse_day;

const UPSERT_FIGURES: &str = "INSERT INTO box_figures (intent, trading_day, mode, signalled_at, \
     first_dispatched_at, entry_filled_at, entry_slippage_units, sources, margin_estimate, \
     projected_day) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10) \
     ON CONFLICT (intent) DO UPDATE SET first_dispatched_at = EXCLUDED.first_dispatched_at, \
     entry_filled_at = EXCLUDED.entry_filled_at, \
     entry_slippage_units = EXCLUDED.entry_slippage_units, sources = EXCLUDED.sources, \
     margin_estimate = EXCLUDED.margin_estimate, projected_day = EXCLUDED.projected_day, \
     projected_at = now() WHERE box_figures.projected_day <= EXCLUDED.projected_day";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FigureRow {
    pub(crate) intent: String,
    pub(crate) trading_day: String,
    pub(crate) mode: &'static str,
    pub(crate) signalled_at_ms: i64,
    pub(crate) first_dispatched_at_ms: Option<i64>,
    pub(crate) entry_filled_at_ms: Option<i64>,
    pub(crate) entry_slippage_units: Option<i64>,
    pub(crate) sources: Option<String>,
    pub(crate) margin_estimate: Option<String>,
}

fn slippage(record: &BoxRecord) -> Option<i128> {
    record.legs.iter().try_fold(0_i128, |total, leg| {
        if leg.filled_units != leg.intent.quantity_units {
            return None;
        }
        let worse = match leg.intent.side {
            Side::Buy => leg.turnover.units() - leg.intent.reference_turnover_units,
            Side::Sell => leg.intent.reference_turnover_units - leg.turnover.units(),
        };
        total.checked_add(worse)
    })
}

fn entry_filled_at(record: &BoxRecord, journal: &[Record]) -> Option<i64> {
    if !record.legs.iter().all(|leg| leg.is_filled()) {
        return None;
    }
    journal
        .iter()
        .filter(|candidate| candidate.event.intent() == record.intent())
        .filter_map(|candidate| match &candidate.event {
            Event::Fill(fill) if fill.phase == BoxPhase::Entry => Some(candidate.at_ms),
            _ => None,
        })
        .max()
}

pub(crate) fn figure_row(record: &BoxRecord, journal: &[Record]) -> Result<FigureRow> {
    let entry = &record.entry;
    let intent = entry.intent.as_str();
    let entry_slippage_units = slippage(record)
        .map(|units| {
            i64::try_from(units).map_err(|_| anyhow!("the slippage of {intent} overflows"))
        })
        .transpose()?;
    Ok(FigureRow {
        intent: intent.to_owned(),
        trading_day: intent.get(..10).unwrap_or_default().to_owned(),
        mode: entry.mode.label(),
        signalled_at_ms: record.opened_at_ms,
        first_dispatched_at_ms: record
            .legs
            .iter()
            .filter_map(|leg| leg.dispatched_at_ms)
            .min(),
        entry_filled_at_ms: entry_filled_at(record, journal),
        entry_slippage_units,
        sources: entry
            .sources
            .as_ref()
            .map(serde_json::to_string)
            .transpose()?,
        margin_estimate: entry
            .margin_estimate
            .as_ref()
            .map(serde_json::to_string)
            .transpose()?,
    })
}

fn at(ms: i64) -> Result<OffsetDateTime> {
    OffsetDateTime::from_unix_timestamp_nanos(i128::from(ms) * 1_000_000)
        .context("a timestamp is out of range")
}

pub(crate) async fn put_figures(
    client: &Transaction<'_>,
    row: &FigureRow,
    day: time::Date,
) -> Result<u64> {
    client
        .execute(
            UPSERT_FIGURES,
            &[
                &row.intent,
                &parse_day(&row.trading_day)?,
                &row.mode,
                &at(row.signalled_at_ms)?,
                &row.first_dispatched_at_ms.map(at).transpose()?,
                &row.entry_filled_at_ms.map(at).transpose()?,
                &row.entry_slippage_units,
                &row.sources,
                &row.margin_estimate,
                &day,
            ],
        )
        .await
        .with_context(|| format!("cannot project the figures of {}", row.intent))
}

#[cfg(test)]
#[path = "../../tests/collector/figures.rs"]
mod tests;
