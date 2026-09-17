use std::path::PathBuf;

use anyhow::{Context, Result};
use serde_json::{Value, json};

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

    tokio::fs::write(&path, bytes)
        .await
        .with_context(|| format!("cannot write {}", path.display()))?;

    Ok(path)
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
            "spot_index_future": report.spot_index_future,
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
