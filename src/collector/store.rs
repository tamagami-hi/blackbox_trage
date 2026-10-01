use anyhow::{Context, Result};
use time::OffsetDateTime;
use tokio_postgres::Client;

use super::figures::put_figures;
use super::projection::{BoxRow, EventRow, FillRow, OrderRow, Projection};
use crate::storage::drain::parse_day;

const UPSERT_BOX: &str = "INSERT INTO execution_box (intent, trading_day, box_key, mode, symbol, \
     expiry, direction, lower_strike_units, upper_strike_units, quantity_units, state, opened_at, \
     closed_at, expected_net_units, gross_edge_units, margin_units, margin_basis, \
     rate_card_version, profile_revision, exit_reason, realised_net_units, detail, projected_day) \
     VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18, \
     $19, $20, $21, $22, $23) \
     ON CONFLICT (intent) DO UPDATE SET state = EXCLUDED.state, closed_at = EXCLUDED.closed_at, \
     exit_reason = EXCLUDED.exit_reason, realised_net_units = EXCLUDED.realised_net_units, \
     detail = EXCLUDED.detail, projected_day = EXCLUDED.projected_day, projected_at = now() \
     WHERE execution_box.projected_day <= EXCLUDED.projected_day";

const UPSERT_ORDER: &str = "INSERT INTO execution_order (intent, phase, leg, role, side, \
     security_id, limit_units, quantity_units, correlation, broker_ref, dispatched_at, \
     acknowledged_at, filled_units, turnover_units, status, rejection, projected_day, attempt) \
     VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18) \
     ON CONFLICT (intent, phase, attempt, leg) DO UPDATE SET limit_units = EXCLUDED.limit_units, \
     quantity_units = EXCLUDED.quantity_units, correlation = EXCLUDED.correlation, \
     broker_ref = EXCLUDED.broker_ref, dispatched_at = EXCLUDED.dispatched_at, \
     acknowledged_at = EXCLUDED.acknowledged_at, filled_units = EXCLUDED.filled_units, \
     turnover_units = EXCLUDED.turnover_units, status = EXCLUDED.status, \
     rejection = EXCLUDED.rejection, projected_day = EXCLUDED.projected_day, \
     projected_at = now() \
     WHERE execution_order.projected_day <= EXCLUDED.projected_day";

const INSERT_FILL: &str = "INSERT INTO execution_fill (fill_id, intent, phase, leg, price_units, \
     quantity_units, filled_at) VALUES ($1, $2, $3, $4, $5, $6, $7) \
     ON CONFLICT (fill_id) DO NOTHING";

const INSERT_EVENT: &str = "INSERT INTO execution_event (journal_day, seq, intent, kind, \
     happened_at, record) VALUES ($1, $2, $3, $4, $5, $6) \
     ON CONFLICT (journal_day, seq) DO NOTHING";

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct Written {
    pub(crate) boxes: u64,
    pub(crate) orders: u64,
    pub(crate) fills: u64,
    pub(crate) events: u64,
    pub(crate) figures: u64,
}

impl Written {
    pub(crate) const fn rows(self) -> u64 {
        self.boxes + self.orders + self.fills + self.events + self.figures
    }
}

fn at(ms: i64) -> Result<OffsetDateTime> {
    OffsetDateTime::from_unix_timestamp_nanos(i128::from(ms) * 1_000_000)
        .context("a timestamp is out of range")
}

fn maybe(ms: Option<i64>) -> Result<Option<OffsetDateTime>> {
    ms.map(at).transpose()
}

async fn put_box(
    client: &tokio_postgres::Transaction<'_>,
    row: &BoxRow,
    day: time::Date,
) -> Result<u64> {
    let trading_day = parse_day(&row.trading_day)?;
    client
        .execute(
            UPSERT_BOX,
            &[
                &row.intent,
                &trading_day,
                &row.box_key,
                &row.mode,
                &row.symbol,
                &row.expiry,
                &row.direction,
                &row.lower_strike_units,
                &row.upper_strike_units,
                &row.quantity_units,
                &row.state,
                &at(row.opened_at_ms)?,
                &maybe(row.closed_at_ms)?,
                &row.expected_net_units,
                &row.gross_edge_units,
                &row.margin_units,
                &row.margin_basis,
                &row.rate_card_version,
                &row.profile_revision,
                &row.exit_reason,
                &row.realised_net_units,
                &row.detail,
                &day,
            ],
        )
        .await
        .with_context(|| format!("cannot project box {}", row.intent))
}

async fn put_order(
    client: &tokio_postgres::Transaction<'_>,
    row: &OrderRow,
    day: time::Date,
) -> Result<u64> {
    client
        .execute(
            UPSERT_ORDER,
            &[
                &row.intent,
                &row.phase,
                &row.leg,
                &row.role,
                &row.side,
                &row.security_id,
                &row.limit_units,
                &row.quantity_units,
                &row.correlation,
                &row.broker_ref,
                &maybe(row.dispatched_at_ms)?,
                &maybe(row.acknowledged_at_ms)?,
                &row.filled_units,
                &row.turnover_units,
                &row.status,
                &row.rejection,
                &day,
                &row.attempt,
            ],
        )
        .await
        .with_context(|| format!("cannot project an order of {}", row.intent))
}

async fn put_fill(client: &tokio_postgres::Transaction<'_>, row: &FillRow) -> Result<u64> {
    client
        .execute(
            INSERT_FILL,
            &[
                &row.fill_id,
                &row.intent,
                &row.phase,
                &row.leg,
                &row.price_units,
                &row.quantity_units,
                &at(row.filled_at_ms)?,
            ],
        )
        .await
        .with_context(|| format!("cannot project fill {}", row.fill_id))
}

async fn put_event(
    client: &tokio_postgres::Transaction<'_>,
    row: &EventRow,
    day: time::Date,
) -> Result<u64> {
    client
        .execute(
            INSERT_EVENT,
            &[
                &day,
                &row.seq,
                &row.intent,
                &row.kind,
                &at(row.happened_at_ms)?,
                &row.record,
            ],
        )
        .await
        .with_context(|| format!("cannot project journal record {}", row.seq))
}

pub(crate) async fn write(client: &mut Client, projection: &Projection) -> Result<Written> {
    let day = parse_day(&projection.journal_day)?;
    let transaction = client
        .transaction()
        .await
        .context("cannot open a projection transaction")?;
    let mut written = Written::default();
    for row in &projection.boxes {
        written.boxes += put_box(&transaction, row, day).await?;
    }
    for row in &projection.orders {
        written.orders += put_order(&transaction, row, day).await?;
    }
    for row in &projection.fills {
        written.fills += put_fill(&transaction, row).await?;
    }
    for row in &projection.events {
        written.events += put_event(&transaction, row, day).await?;
    }
    for row in &projection.figures {
        written.figures += put_figures(&transaction, row, day).await?;
    }
    transaction
        .commit()
        .await
        .context("cannot commit the projection")?;
    Ok(written)
}
