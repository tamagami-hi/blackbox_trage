use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, Result, bail};
use reqwest::Client;

use super::pacing::{Bucket, Pacer, Priority};

const INSTRUMENT_MASTER_URL: &str = "https://images.dhan.co/api-data/api-scrip-master-detailed.csv";
const INSTRUMENT_DIRECTORY: &str = "data/instruments";
const MIN_MASTER_BYTES: usize = 1024 * 1024;
const HTTP_TIMEOUT_SECONDS: u64 = 120;
const MAX_ATTEMPTS: u32 = 3;
const RETRY_GAP: Duration = Duration::from_millis(1_500);

pub(crate) struct Downloaded {
    pub(crate) path: PathBuf,
    pub(crate) reused: bool,
    pub(crate) bytes: u64,
}

pub(crate) async fn download_instrument_master(as_of: &str, pacer: &Pacer) -> Result<Downloaded> {
    if !pacer.permit(Bucket::NonTrading, Priority::Background).await {
        anyhow::bail!("the rate pacer is gone, so the instrument master cannot be fetched");
    }
    instrument_master_in(&crate::config::data_path(INSTRUMENT_DIRECTORY), as_of).await
}

async fn instrument_master_in(instrument_directory: &Path, as_of: &str) -> Result<Downloaded> {
    let instrument_path = instrument_directory.join(format!("{as_of}.csv"));

    if let Ok(existing) = tokio::fs::metadata(&instrument_path).await {
        let reused = Downloaded {
            path: instrument_path,
            reused: true,
            bytes: existing.len(),
        };
        announce(as_of, &reused);
        return Ok(reused);
    }

    let instrument_data = download_with_retry().await?;

    tokio::fs::create_dir_all(instrument_directory)
        .await
        .with_context(|| {
            format!(
                "Failed to create instrument directory: {}",
                instrument_directory.display()
            )
        })?;

    let bytes = instrument_data.len() as u64;
    let destination = instrument_path.clone();
    tokio::task::spawn_blocking(move || persist(&destination, &instrument_data))
        .await
        .map_err(|error| anyhow::anyhow!("the instrument master write task failed: {error}"))??;

    let fetched = Downloaded {
        path: instrument_path,
        reused: false,
        bytes,
    };
    announce(as_of, &fetched);
    Ok(fetched)
}

fn announce(as_of: &str, downloaded: &Downloaded) {
    let outcome = if downloaded.reused {
        "already downloaded"
    } else {
        "saved to"
    };
    println!(
        "Dhan instrument master for {as_of} {outcome}: {} ({} bytes)",
        downloaded.path.display(),
        downloaded.bytes
    );
}

async fn download_with_retry() -> Result<Vec<u8>> {
    let mut last_error = None;
    for attempt in 1..=MAX_ATTEMPTS {
        match download_once().await {
            Ok(instrument_data) => return Ok(instrument_data),
            Err(error) => last_error = Some(error),
        }
        if attempt < MAX_ATTEMPTS {
            eprintln!(
                "instrument master download attempt {attempt} of {MAX_ATTEMPTS} failed, \
                 retrying in {}ms",
                RETRY_GAP.as_millis()
            );
            tokio::time::sleep(RETRY_GAP).await;
        }
    }
    Err(last_error.unwrap_or_else(|| {
        anyhow::anyhow!("the instrument master download failed for an unknown reason")
    }))
}

async fn download_once() -> Result<Vec<u8>> {
    let instrument_data = Client::builder()
        .timeout(Duration::from_secs(HTTP_TIMEOUT_SECONDS))
        .build()
        .map_err(|_| anyhow::anyhow!("could not build the instrument master client"))?
        .get(INSTRUMENT_MASTER_URL)
        .send()
        .await
        .context("Failed to download Dhan instrument master")?
        .error_for_status()
        .context("Dhan instrument master request returned an error")?
        .bytes()
        .await
        .context("Failed to read Dhan instrument master response")?;

    if instrument_data.len() < MIN_MASTER_BYTES {
        bail!(
            "Dhan instrument master came back as {} bytes, below the {MIN_MASTER_BYTES} a \
             complete master has never been under; refusing to store a truncated download",
            instrument_data.len()
        );
    }

    Ok(instrument_data.to_vec())
}

fn persist(path: &Path, bytes: &[u8]) -> Result<()> {
    let parent = path
        .parent()
        .context("instrument master path has no directory")?;
    let mut temporary = tempfile::NamedTempFile::new_in(parent)
        .context("cannot create a temporary instrument master")?;
    temporary
        .write_all(bytes)
        .context("cannot write the instrument master")?;
    temporary
        .as_file()
        .sync_all()
        .context("cannot flush the instrument master")?;
    temporary
        .persist(path)
        .map_err(|_| anyhow::anyhow!("cannot move the instrument master into place"))?;
    Ok(())
}

#[cfg(test)]
#[path = "../../tests/dhan_api/instrument_dl.rs"]
mod tests;
