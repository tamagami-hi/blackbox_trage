mod box_arbitrage;
mod collector;
mod common;
mod config;
mod control;
mod dhan;
mod market;
mod market_data;
mod metrics;
mod otp;
mod pipeline;
mod runtime;
mod server;
mod storage;
mod telegram;

use std::future::Future;

use anyhow::Result;

#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() -> Result<()> {
    config::load_env()?;

    match std::env::args().nth(1).as_deref() {
        Some("--totp") => print_totp(),
        Some("--box-math") => box_arbitrage::strategy::report::print(),
        Some("--box-scan") => box_arbitrage::watcher::bench::run(),
        Some("--telemetry-bench") => server::bench::run(std::env::args().nth(2)),
        Some("--dhan-login") => on_background(server::login_only()),
        Some("--catalog") => on_background(server::catalog_only()),
        Some("--paper-box") => on_background(box_arbitrage::execution::report::run()),
        Some("--order-reads") => on_background(server::order_reads_only()),
        Some("--order-stream") => on_background(server::order_stream_only()),
        Some("--depth-probe") => on_background(server::depth_probe_only(std::env::args().nth(2))),
        _ => serve(),
    }
}

fn on_background(work: impl Future<Output = Result<()>>) -> Result<()> {
    runtime::build()?.background.block_on(work)
}

fn serve() -> Result<()> {
    let runtimes = runtime::build()?;
    runtime::announce(&runtimes);
    let trading = runtimes.trading.handle().clone();
    runtimes.background.block_on(server::run(trading))
}

fn print_totp() -> Result<()> {
    let (code, remaining) = dhan::dhan_oauth::totp::current_code()?;
    println!("{code}  valid for another {remaining}s");
    Ok(())
}
