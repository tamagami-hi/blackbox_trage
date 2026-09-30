pub(crate) mod bench;
pub(crate) mod engine;
pub(crate) mod http;
pub(crate) mod report;
pub(crate) mod state;

use anyhow::{Context, Result};
use tokio::runtime::Handle;

use crate::control::revisions::{self, Carried};
use crate::dhan::pacing::{self, Bucket, Ceilings, Pacer};

pub(crate) use state::EngineState;

fn paced(on: &Handle) -> Result<Pacer> {
    let Some(ceilings) = Ceilings::documented() else {
        anyhow::bail!("the documented Dhan ceilings leave no capacity reserved for orders");
    };
    let (pacer, scheduler) = Pacer::new(ceilings);
    drop(on.spawn(pacing::run(scheduler)));
    Ok(pacer)
}

pub(crate) async fn catalog_only() -> Result<()> {
    let engine = EngineState::new();
    let as_of = crate::market::ist_today()?;
    let catalog = engine::load_universe(
        &engine,
        &as_of,
        &paced(&Handle::current())?,
        &std::collections::BTreeMap::new(),
    )
    .await?;
    report::report_catalog(&catalog);
    let path = crate::box_arbitrage::universe::write_master_list(
        &catalog,
        &as_of,
        crate::box_arbitrage::universe::band::STRIKES_PER_SIDE,
    )
    .await?;
    println!("Subscription master list written to {}", path.display());
    Ok(())
}

pub(crate) async fn order_reads_only() -> Result<()> {
    let engine = EngineState::new();
    let pacer = paced(&Handle::current())?;
    let credentials =
        crate::dhan::dhan_oauth::get_credentials(&engine, Some(state::LoginDrive::Cached), &pacer)
            .await
            .context("the order books can only be read with a session already on disk")?;
    let reader =
        crate::dhan::orders::reads::Reader::live(&credentials.client_id, &credentials.access_token)
            .map_err(|detail| anyhow::anyhow!(detail))?;
    crate::dhan::orders::report::print(&reader, &pacer).await
}

pub(crate) async fn order_stream_only() -> Result<()> {
    let engine = EngineState::new();
    let pacer = paced(&Handle::current())?;
    let credentials =
        crate::dhan::dhan_oauth::get_credentials(&engine, Some(state::LoginDrive::Cached), &pacer)
            .await
            .context("the order stream can only be probed with a session already on disk")?;
    let endpoint = crate::dhan::order_stream::Endpoint::dhan(
        &credentials.client_id,
        &credentials.access_token,
    );
    crate::dhan::order_stream::probe(&endpoint, std::time::Duration::from_secs(15))
        .await
        .map_err(|detail| anyhow::anyhow!(detail))
}

pub(crate) async fn depth_probe_only(security_id: Option<String>) -> Result<()> {
    println!("{}", crate::dhan::depth_probe::STOP_THE_ENGINE_FIRST);
    let Some(security_id) = security_id else {
        anyhow::bail!(
            "--depth-probe needs a live contract's security id from today's instrument master: \
             cargo run -- --depth-probe 51382"
        );
    };
    let engine = EngineState::new();
    let pacer = paced(&Handle::current())?;
    let credentials =
        crate::dhan::dhan_oauth::get_credentials(&engine, Some(state::LoginDrive::Cached), &pacer)
            .await
            .context("the depth probe can only run with a session already on disk")?;
    let probe = crate::dhan::depth_probe::Probe {
        feed_url: crate::dhan::dhan_ws::feed_url(&credentials.client_id, &credentials.access_token),
        depth_url: crate::dhan::depth_packets::depth_url(
            &credentials.client_id,
            &credentials.access_token,
        ),
        order: crate::dhan::order_stream::Endpoint::dhan(
            &credentials.client_id,
            &credentials.access_token,
        ),
        security_id,
        hold: crate::dhan::depth_probe::HOLD,
        empty_hold: crate::dhan::depth_probe::EMPTY_HOLD,
    };
    let findings = crate::dhan::depth_probe::run(&probe)
        .await
        .map_err(|detail| anyhow::anyhow!(detail))?;
    println!("{}", findings.summary());
    Ok(())
}

pub(crate) async fn login_only() -> Result<()> {
    let engine = EngineState::new();
    engine.attach_journal();
    let addr = http::listen_addr()?;

    let serving = tokio::spawn({
        let engine = engine.clone();
        async move { http::serve(engine, addr).await }
    });

    let outcome = crate::dhan::dhan_oauth::login(
        &engine,
        crate::server::state::LoginDrive::Scheduled,
        &paced(&Handle::current())?,
    )
    .await;
    serving.abort();

    outcome.map(|_| {
        println!("Start the engine without --dhan-login to run it.");
    })
}

fn carry_saved_profiles() {
    let legacy = revisions::legacy_path();
    let current = revisions::path();
    match revisions::carry_legacy(&legacy, &current) {
        Ok(Carried::Nothing) => {}
        Ok(Carried::Moved) => println!(
            "Saved profiles moved from {} to {}, inside the data directory.",
            legacy.display(),
            current.display()
        ),
        Ok(Carried::LeftBeside) => println!(
            "{} is ignored: the saved profiles are read from {}.",
            legacy.display(),
            current.display()
        ),
        Err(error) => eprintln!(
            "The saved profiles at {} could not be moved, so none are loaded this run: {error:#}",
            legacy.display()
        ),
    }
}

pub(crate) async fn run(trading: Handle) -> Result<()> {
    carry_saved_profiles();
    let engine = EngineState::new();
    engine.attach_journal();
    engine.announce_start();
    match engine.database().ensure_schema().await {
        Ok(0) => println!("Postgres schema is up to date."),
        Ok(applied) => println!("Postgres schema updated, {applied} migration(s) applied."),
        Err(error) => eprintln!(
            "Postgres unavailable, continuing with file storage only \
             and retrying each cycle: {error:#}"
        ),
    }
    let addr = http::listen_addr()?;

    let serving = tokio::spawn({
        let engine = engine.clone();
        async move { http::serve(engine, addr).await }
    });

    let pacer = paced(&trading)?;
    println!(
        "One scheduler paces every Dhan REST call this process makes. margincalculator is \
         metered as {}, not read from Dhan's page here",
        Bucket::margin_bucket_evidence()
    );

    let background = Handle::current();
    let running = trading.spawn({
        let engine = engine.clone();
        async move { engine::run(engine, pacer, background).await }
    });

    drop(tokio::spawn({
        let engine = engine.clone();
        async move { engine::schedule::run(engine).await }
    }));

    drop(tokio::spawn({
        let engine = engine.clone();
        async move { crate::collector::task::run(engine).await }
    }));

    drop(tokio::spawn({
        let engine = engine.clone();
        async move { crate::telegram::inbound::run(engine).await }
    }));

    tokio::select! {
        joined = serving => {
            joined?.context("HTTP server stopped")?;
        }
        joined = running => {
            joined?.context("engine loop stopped")?;
        }
    }

    Ok(())
}
