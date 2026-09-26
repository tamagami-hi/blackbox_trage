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
mod server;
mod storage;
mod telegram;

use anyhow::Result;

#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

#[tokio::main]
async fn main() -> Result<()> {
    config::load_env()?;

    match std::env::args().nth(1).as_deref() {
        Some("--dhan-login") => server::login_only().await,
        Some("--catalog") => server::catalog_only().await,
        Some("--totp") => print_totp(),
        Some("--box-math") => box_arbitrage::strategy::report::print(),
        Some("--box-scan") => box_arbitrage::watcher::bench::run(),
        Some("--paper-box") => box_arbitrage::execution::report::run().await,
        Some("--order-reads") => server::order_reads_only().await,
        Some("--order-stream") => server::order_stream_only().await,
        _ => server::run().await,
    }
}

fn print_totp() -> Result<()> {
    let (code, remaining) = dhan::dhan_oauth::totp::current_code()?;
    println!("{code}  valid for another {remaining}s");
    Ok(())
}
