pub(crate) mod engine;
pub(crate) mod http;
pub(crate) mod report;
pub(crate) mod state;

use anyhow::{Context, Result};

use crate::control::revisions::{self, Carried};
use crate::dhan_api::pacing::{self, Bucket, Ceilings, Pacer};

pub(crate) use state::EngineState;

fn paced() -> Result<Pacer> {
    let Some(ceilings) = Ceilings::documented() else {
        anyhow::bail!("the documented Dhan ceilings leave no capacity reserved for orders");
    };
    let (pacer, scheduler) = Pacer::new(ceilings);
    drop(tokio::spawn(pacing::run(scheduler)));
    Ok(pacer)
}

pub(crate) async fn catalog_only() -> Result<()> {
    let engine = EngineState::new();
    let as_of = crate::market::ist_today()?;
    let catalog = engine::load_universe(
        &engine,
        &as_of,
        &paced()?,
        &std::collections::BTreeMap::new(),
    )
    .await?;
    report::report_catalog(&catalog);
    let path = crate::dhan_api::instruments::write_master_list(&catalog, &as_of).await?;
    println!("Subscription master list written to {}", path.display());
    Ok(())
}

pub(crate) async fn order_reads_only() -> Result<()> {
    let engine = EngineState::new();
    let pacer = paced()?;
    let credentials = crate::dhan_api::dhan_oauth::get_credentials(
        &engine,
        Some(state::LoginDrive::Cached),
        &pacer,
    )
    .await
    .context("the order books can only be read with a session already on disk")?;
    let reader = crate::dhan_api::orders::reads::Reader::live(
        &credentials.client_id,
        &credentials.access_token,
    )
    .map_err(|detail| anyhow::anyhow!(detail))?;
    crate::dhan_api::orders::report::print(&reader, &pacer).await
}

pub(crate) async fn order_stream_only() -> Result<()> {
    let engine = EngineState::new();
    let pacer = paced()?;
    let credentials = crate::dhan_api::dhan_oauth::get_credentials(
        &engine,
        Some(state::LoginDrive::Cached),
        &pacer,
    )
    .await
    .context("the order stream can only be probed with a session already on disk")?;
    let endpoint = crate::dhan_api::order_stream::Endpoint::dhan(
        &credentials.client_id,
        &credentials.access_token,
    );
    crate::dhan_api::order_stream::probe(&endpoint, std::time::Duration::from_secs(15))
        .await
        .map_err(|detail| anyhow::anyhow!(detail))
}

pub(crate) async fn login_only() -> Result<()> {
    let engine = EngineState::new();
    engine.attach_journal();
    let addr = http::listen_addr()?;

    let serving = tokio::spawn({
        let engine = engine.clone();
        async move { http::serve(engine, addr).await }
    });

    let outcome = crate::dhan_api::dhan_oauth::login(
        &engine,
        crate::server::state::LoginDrive::Scheduled,
        &paced()?,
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

pub(crate) async fn run() -> Result<()> {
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

    let pacer = paced()?;
    println!(
        "One scheduler paces every Dhan REST call this process makes. margincalculator is \
         metered as {}, not read from Dhan's page here",
        Bucket::margin_bucket_evidence()
    );

    let running = tokio::spawn({
        let engine = engine.clone();
        async move { engine::run(engine, pacer).await }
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
