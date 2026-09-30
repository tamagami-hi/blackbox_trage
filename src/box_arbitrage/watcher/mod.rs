pub(crate) mod bench;
pub(crate) mod config;
pub(crate) mod cycle;
pub(crate) mod deep_stage;
pub(crate) mod dispatch;
pub(crate) mod duplication;
pub(crate) mod evaluator;
pub(crate) mod launch;
pub(crate) mod monitor;
pub(crate) mod outcome;
pub(crate) mod pairs;
pub(crate) mod pending;
pub(crate) mod promotion;
pub(crate) mod scheduler;
pub(crate) mod stats;
pub(crate) mod summaries;
pub(crate) mod watchlist;

#[cfg(test)]
#[path = "../../../tests/box_arbitrage/watcher/support.rs"]
pub(crate) mod support;
