use std::fs;
use std::path::Path;

use anyhow::{Context, Result};

use crate::market::clock;

pub(crate) const RETENTION_DAYS: i64 = 14;

pub(crate) fn stamped_days(root: &Path, prefix: &str, suffix: &str) -> Vec<String> {
    let Ok(entries) = fs::read_dir(root) else {
        return Vec::new();
    };
    let mut days: Vec<String> = entries
        .filter_map(|entry| entry.ok())
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            let stem = name.strip_prefix(prefix)?.strip_suffix(suffix)?;
            clock::day_number_of(stem).ok().map(|_| stem.to_owned())
        })
        .collect();
    days.sort_unstable();
    days.reverse();
    days
}

pub(crate) fn sweep(
    root: &Path,
    prefix: &str,
    suffix: &str,
    keep_days: i64,
    now_seconds: i64,
) -> Result<Vec<String>> {
    let oldest = clock::ist_day_number(now_seconds) - keep_days + 1;
    let mut pruned = Vec::new();
    for day in stamped_days(root, prefix, suffix) {
        let Ok(number) = clock::day_number_of(&day) else {
            continue;
        };
        if number >= oldest {
            continue;
        }
        let path = root.join(format!("{prefix}{day}{suffix}"));
        fs::remove_file(&path).with_context(|| format!("cannot remove {}", path.display()))?;
        pruned.push(day);
    }
    Ok(pruned)
}

#[cfg(test)]
#[path = "../../tests/storage/retention.rs"]
mod tests;
