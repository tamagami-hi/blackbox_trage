use std::io::Write;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde_json::{Value, json};

use super::band;
use super::master::{ChainKind, STRIKE_SCALE};
use super::subscription::{
    Catalog, MAX_CONNECTIONS, MAX_INSTRUMENTS, MAX_PER_CONNECTION, MAX_PER_MESSAGE, Pool,
};

const LIST_DIRECTORY: &str = "data/subscriptions";

pub(crate) async fn write_master_list(catalog: &Catalog, as_of: &str) -> Result<PathBuf> {
    let directory = crate::config::data_path(LIST_DIRECTORY);
    tokio::fs::create_dir_all(&directory)
        .await
        .with_context(|| format!("cannot create {}", directory.display()))?;

    let path = directory.join(format!("{as_of}.json"));
    let bytes = serde_json::to_vec_pretty(&document(catalog, as_of))
        .context("cannot serialise the subscription master list")?;

    let destination = path.clone();
    tokio::task::spawn_blocking(move || persist(&destination, &bytes))
        .await
        .map_err(|error| anyhow::anyhow!("the master list write task failed: {error}"))??;

    Ok(path)
}

fn persist(path: &Path, bytes: &[u8]) -> Result<()> {
    let parent = path.parent().context("master list path has no directory")?;
    let mut temporary =
        tempfile::NamedTempFile::new_in(parent).context("cannot create a temporary master list")?;
    temporary
        .write_all(bytes)
        .context("cannot write the master list")?;
    temporary
        .as_file()
        .sync_all()
        .context("cannot flush the master list")?;
    temporary
        .persist(path)
        .map_err(|_| anyhow::anyhow!("cannot move the master list into place"))?;
    Ok(())
}

fn document(catalog: &Catalog, as_of: &str) -> Value {
    let report = &catalog.report;

    json!({
        "as_of": as_of,
        "limits": {
            "per_message": MAX_PER_MESSAGE,
            "per_connection": MAX_PER_CONNECTION,
            "connections": MAX_CONNECTIONS,
            "account_ceiling": MAX_INSTRUMENTS,
        },
        "totals": {
            "instruments": catalog.len(),
            "messages": catalog.message_count(),
            "connections_required": catalog.connections_required(),
            "spare_in_one_connection": MAX_PER_CONNECTION.saturating_sub(catalog.len()),
        },
        "universe": {
            "index_underlyings": report.index_underlyings,
            "stock_underlyings": report.stock_underlyings,
            "spot_index": report.spot_index,
            "spot_equity": report.spot_equity,
            "unresolved": report.unresolved.iter()
                .map(|key| json!({ "segment": key.segment.as_str(), "symbol": key.symbol }))
                .collect::<Vec<_>>(),
        },
        "chains": report.index_chains.iter()
            .map(|chain| json!({
                "segment": chain.underlying.segment.as_str(),
                "symbol": chain.underlying.symbol,
                "expiry": chain.expiry,
                "contracts": chain.contracts,
            }))
            .collect::<Vec<_>>(),
        "planned_band": {
            "strikes_per_side": band::STRIKES_PER_SIDE,
            "ladders": report.band_chains,
            "legs": report.band_legs,
            "note": "the second batch; ATM needs a first spot print before it can be selected",
            "chains": catalog.ladders.iter()
                .map(|(key, ladder)| json!({
                    "segment": ladder.segment.as_str(),
                    "symbol": key.symbol,
                    "expiry": ladder.expiry,
                    "kind": match ladder.kind {
                        ChainKind::Index => "index",
                        ChainKind::Stock => "stock",
                    },
                    "lot_size": ladder.lot_size,
                    "strike_step": ladder.step_units as f64 / STRIKE_SCALE,
                    "eligible_strikes": ladder.strikes().len(),
                    "planned_legs": ladder.planned_legs(band::STRIKES_PER_SIDE),
                    "ladder": ladder.strikes().iter()
                        .filter_map(|strike| {
                            let (call, put) = ladder.pair_at(*strike)?;
                            Some(json!({
                                "strike": *strike as f64 / STRIKE_SCALE,
                                "CE": call,
                                "PE": put,
                            }))
                        })
                        .collect::<Vec<_>>(),
                }))
                .collect::<Vec<_>>(),
        },
        "pools": [pool(&catalog.spot), pool(&catalog.index_options)],
    })
}

fn pool(pool: &Pool) -> Value {
    json!({
        "label": pool.label,
        "instruments": pool.len(),
        "messages": pool.message_count(),
        "connections_required": pool.connections_required(),
        "message_batches": pool.messages()
            .map(|batch| batch.iter()
                .map(|subscription| json!({
                    "ExchangeSegment": subscription.segment.as_str(),
                    "SecurityId": subscription.security_id,
                }))
                .collect::<Vec<_>>())
            .collect::<Vec<_>>(),
    })
}
