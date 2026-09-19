use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::mpsc::{self, Sender};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::market::clock;

pub(crate) const RETENTION_DAYS: i64 = 7;
const MAX_RECORDS_PER_DAY: usize = 20_000;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Severity {
    Info,
    Warn,
    Error,
    Success,
    Message,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Record {
    pub(crate) at_ms: i64,
    pub(crate) severity: Severity,
    pub(crate) source: String,
    pub(crate) text: String,
}

enum Command {
    Append(Record),
    Sweep,
}

pub(crate) struct Journal {
    sender: OnceLock<Sender<Command>>,
}

impl Journal {
    pub(crate) const fn detached() -> Self {
        Self {
            sender: OnceLock::new(),
        }
    }

    pub(crate) fn attach(&self, root: PathBuf) {
        let (sender, receiver) = mpsc::channel::<Command>();
        if self.sender.set(sender).is_err() {
            return;
        }
        let announced = root.clone();
        std::thread::Builder::new()
            .name("activity-journal".to_owned())
            .spawn(move || {
                if let Err(error) = sweep(&root, clock::now_seconds()) {
                    eprintln!("activity retention sweep failed: {error:#}");
                }
                while let Ok(command) = receiver.recv() {
                    match command {
                        Command::Append(record) => {
                            if let Err(error) = append(&root, &record) {
                                eprintln!("could not journal an activity record: {error:#}");
                            }
                        }
                        Command::Sweep => {
                            if let Err(error) = sweep(&root, clock::now_seconds()) {
                                eprintln!("activity retention sweep failed: {error:#}");
                            }
                        }
                    }
                }
            })
            .map_or_else(
                |error| eprintln!("could not start the activity journal: {error}"),
                |_| println!("Activity journal writing to {}", announced.display()),
            );
    }

    pub(crate) fn append(&self, record: Record) {
        if let Some(sender) = self.sender.get() {
            let _ = sender.send(Command::Append(record));
        }
    }

    pub(crate) fn sweep(&self) {
        if let Some(sender) = self.sender.get() {
            let _ = sender.send(Command::Sweep);
        }
    }

    pub(crate) fn is_attached(&self) -> bool {
        self.sender.get().is_some()
    }
}

pub(crate) fn root() -> PathBuf {
    crate::config::data_path("data/activity")
}

fn day_file(root: &Path, at_ms: i64) -> PathBuf {
    let day = clock::ist_day_number(at_ms / 1_000);
    root.join(format!("{}.jsonl", clock::iso_date(day)))
}

pub(crate) fn append(root: &Path, record: &Record) -> Result<()> {
    fs::create_dir_all(root).context("cannot create the activity directory")?;
    let path = day_file(root, record.at_ms);
    let mut line = serde_json::to_vec(record).context("cannot encode an activity record")?;
    line.push(b'\n');
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .with_context(|| format!("cannot open {}", path.display()))?;
    file.write_all(&line)
        .with_context(|| format!("cannot append to {}", path.display()))?;
    Ok(())
}

pub(crate) fn days(root: &Path) -> Vec<String> {
    let Ok(entries) = fs::read_dir(root) else {
        return Vec::new();
    };
    let mut days: Vec<String> = entries
        .filter_map(|entry| entry.ok())
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            let stem = name.strip_suffix(".jsonl")?;
            clock::day_number_of(stem).ok().map(|_| stem.to_owned())
        })
        .collect();
    days.sort_unstable();
    days.reverse();
    days
}

pub(crate) fn read(root: &Path, day: &str) -> Result<Vec<Record>> {
    clock::day_number_of(day).context("activity day must be YYYY-MM-DD")?;
    let path = root.join(format!("{day}.jsonl"));
    let file = match File::open(&path) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error).context("cannot read the activity day"),
    };
    let mut records = Vec::new();
    for line in BufReader::new(file).lines() {
        let line = line.context("cannot read an activity line")?;
        if line.trim().is_empty() {
            continue;
        }
        match serde_json::from_str::<Record>(&line) {
            Ok(record) => records.push(record),
            Err(_) => continue,
        }
        if records.len() >= MAX_RECORDS_PER_DAY {
            break;
        }
    }
    Ok(records)
}

pub(crate) fn sweep(root: &Path, now_seconds: i64) -> Result<()> {
    let oldest = clock::ist_day_number(now_seconds) - RETENTION_DAYS + 1;
    for day in days(root) {
        let Ok(number) = clock::day_number_of(&day) else {
            continue;
        };
        if number < oldest {
            let path = root.join(format!("{day}.jsonl"));
            fs::remove_file(&path).with_context(|| format!("cannot remove {}", path.display()))?;
            println!("Pruned activity log for {day}");
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "../../tests/storage/activity.rs"]
mod tests;
