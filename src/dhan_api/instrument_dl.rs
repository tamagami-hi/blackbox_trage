use std::io::Write;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use reqwest::Client;

const INSTRUMENT_MASTER_URL: &str = "https://images.dhan.co/api-data/api-scrip-master-detailed.csv";
const INSTRUMENT_DIRECTORY: &str = "data/instruments";
const MIN_MASTER_BYTES: usize = 1024 * 1024;

pub(crate) async fn download_instrument_master(as_of: &str) -> Result<PathBuf> {
    let instrument_directory = crate::config::data_path(INSTRUMENT_DIRECTORY);
    let instrument_path = instrument_directory.join(format!("{as_of}.csv"));

    if tokio::fs::try_exists(&instrument_path)
        .await
        .unwrap_or(false)
    {
        println!(
            "Dhan instrument master for {as_of} already downloaded: {}",
            instrument_path.display()
        );
        return Ok(instrument_path);
    }

    let instrument_data = Client::new()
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

    tokio::fs::create_dir_all(&instrument_directory)
        .await
        .with_context(|| {
            format!(
                "Failed to create instrument directory: {}",
                instrument_directory.display()
            )
        })?;

    let destination = instrument_path.clone();
    tokio::task::spawn_blocking(move || persist(&destination, &instrument_data))
        .await
        .map_err(|error| anyhow::anyhow!("the instrument master write task failed: {error}"))??;

    println!(
        "Dhan instrument master for {as_of} saved to {}",
        instrument_path.display()
    );
    Ok(instrument_path)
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
