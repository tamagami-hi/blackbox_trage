use std::sync::atomic::{AtomicUsize, Ordering};

use anyhow::{Context, Result};
use tokio::runtime::{Builder, Runtime};

pub(crate) const WORKERS: usize = 2;
pub(crate) const BACKGROUND_NICER_BY: i32 = 10;
const TRADING: &str = "trading";
const BACKGROUND: &str = "background";

pub(crate) struct Runtimes {
    pub(crate) trading: Runtime,
    pub(crate) background: Runtime,
    started_at: i32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Niceness {
    pub(crate) trading: Option<i32>,
    pub(crate) background: Option<i32>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Wanted {
    pub(crate) trading: i32,
    pub(crate) background: i32,
}

pub(crate) fn available_cores() -> usize {
    std::thread::available_parallelism().map_or(0, std::num::NonZeroUsize::get)
}

fn own_nice() -> Option<i32> {
    rustix::process::getpriority_process(None).ok()
}

pub(crate) fn wanted_from(started_at: i32) -> Wanted {
    Wanted {
        trading: started_at,
        background: started_at.saturating_add(BACKGROUND_NICER_BY),
    }
}

pub(crate) fn build() -> Result<Runtimes> {
    let started_at = own_nice().unwrap_or(0);
    let wanted = wanted_from(started_at);
    Ok(Runtimes {
        trading: runtime(TRADING, wanted.trading)?,
        background: runtime(BACKGROUND, wanted.background)?,
        started_at,
    })
}

fn runtime(name: &'static str, nice: i32) -> Result<Runtime> {
    let naming = AtomicUsize::new(0);
    Builder::new_multi_thread()
        .worker_threads(WORKERS)
        .thread_name_fn(move || format!("{name}-{}", naming.fetch_add(1, Ordering::Relaxed)))
        .on_thread_start(move || soften(nice))
        .enable_all()
        .build()
        .with_context(|| format!("the {name} runtime could not be started"))
}

fn soften(wanted: i32) {
    let Some(current) = own_nice() else {
        return;
    };
    if wanted > current {
        let _lowered = rustix::process::setpriority_process(None, wanted);
    }
}

fn nice_on(runtime: &Runtime) -> Option<i32> {
    runtime
        .block_on(runtime.spawn(async { own_nice() }))
        .ok()
        .flatten()
}

pub(crate) fn observed(runtimes: &Runtimes) -> Niceness {
    Niceness {
        trading: nice_on(&runtimes.trading),
        background: nice_on(&runtimes.background),
    }
}

pub(crate) fn wanted(runtimes: &Runtimes) -> Wanted {
    wanted_from(runtimes.started_at)
}

fn read_as(observed: Option<i32>, wanted: i32) -> String {
    match observed {
        Some(nice) if nice == wanted => format!("nice {nice}"),
        Some(nice) => format!("nice {nice}, not the {wanted} asked for"),
        None => format!("an unreadable nice value, not the {wanted} asked for"),
    }
}

pub(crate) fn announcement(available_cores: usize, wanted: Wanted, observed: Niceness) -> String {
    format!(
        "Two runtimes of {WORKERS} workers on {available_cores} cores, unpinned: trading at {}, \
         background at {}",
        read_as(observed.trading, wanted.trading),
        read_as(observed.background, wanted.background)
    )
}

pub(crate) fn announce(runtimes: &Runtimes) {
    println!(
        "{}",
        announcement(available_cores(), wanted(runtimes), observed(runtimes))
    );
}

#[cfg(test)]
#[path = "../tests/runtime/cores.rs"]
mod tests;
