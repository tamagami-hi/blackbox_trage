mod collector;
mod config;
mod control;
mod dhan_api;
mod execution;
mod margin;
mod market;
mod market_data;
mod metrics;
mod otp;
mod pipeline;
mod server;
mod storage;
mod strategy;
mod telegram;
mod watcher;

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
        Some("--box-math") => strategy::report::print(),
        Some("--box-scan") => watcher::bench::run(),
        Some("--paper-box") => execution::report::run().await,
        Some("--order-reads") => server::order_reads_only().await,
        Some("--order-stream") => server::order_stream_only().await,
        _ => server::run().await,
    }
}

fn print_totp() -> Result<()> {
    let (code, remaining) = dhan_api::dhan_oauth::totp::current_code()?;
    println!("{code}  valid for another {remaining}s");
    Ok(())
}
