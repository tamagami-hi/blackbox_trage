use std::sync::Arc;

use tokio::sync::watch;

use super::hold;
use crate::box_arbitrage::execution::carry;
use crate::box_arbitrage::execution::executioner::{
    COMMAND_CAPACITY, Executioner, run as run_executioner,
};
use crate::box_arbitrage::execution::journal::journal_path;
use crate::box_arbitrage::execution::line::{CommandLine, UpdateLine};
use crate::box_arbitrage::execution::orders::Exposure;
use crate::box_arbitrage::execution::records::Record;
use crate::box_arbitrage::execution::venue::Venue;
use crate::box_arbitrage::margin::exact::{self, Estimates, ExactStage, Riders, Tracked};
use crate::box_arbitrage::margin::poll::{Legs, QuotedLegs, merged};
use crate::box_arbitrage::margin::table::{Entry, MarginTable};
use crate::box_arbitrage::watcher::scheduler::Riding;
use crate::dhan::instruments::segments::ExchangeSegment;
use crate::dhan::orders::venue::DhanVenue;
use crate::dhan::pacing::Pacer;
use crate::server::state::{EngineState, EventKind};
use crate::telegram::{Notice, Topic};

#[derive(Clone)]
pub(crate) struct ExecutionChannels {
    pub(crate) commands: CommandLine,
    pub(crate) exposure: watch::Receiver<Arc<Exposure>>,
    pub(crate) quoted: watch::Receiver<Arc<QuotedLegs>>,
    pub(crate) riding: Riding,
}

pub(super) struct Execution {
    day: String,
    channels: ExecutionChannels,
}

impl Execution {
    pub(super) fn holds_live(&self) -> bool {
        hold::holds_live(&self.channels.exposure.borrow())
    }
}

async fn carried_into(day: &str) -> Result<Vec<Record>, String> {
    let day = day.to_owned();
    match tokio::task::spawn_blocking(move || carry::from_previous(&day)).await {
        Ok(Ok(carried)) => Ok(carried),
        Ok(Err(error)) => Err(format!("{error:#}")),
        Err(error) => Err(format!("the carry read did not finish: {error}")),
    }
}

fn venue_for(pacer: &Pacer) -> Option<Arc<dyn Venue>> {
    crate::server::state::environment()
        .live_execution_built
        .then(|| Arc::new(DhanVenue::new(pacer.clone())) as Arc<dyn Venue>)
}

fn estimates_of(table: watch::Receiver<Arc<MarginTable>>) -> Estimates {
    Arc::new(move |key| match table.borrow().entry(key) {
        Some(Entry::Measured {
            per_lot,
            observed_at_ms,
        }) => Some((*per_lot, *observed_at_ms)),
        Some(Entry::Failed { .. }) | None => None,
    })
}

fn riders_of(ridden: watch::Receiver<Arc<Vec<Legs>>>) -> Riders {
    Arc::new(move || ridden.borrow().to_vec())
}

fn tracked_into(
    quoting: watch::Sender<Arc<QuotedLegs>>,
    ridden: watch::Receiver<Arc<Vec<Legs>>>,
) -> Tracked {
    Arc::new(move |read, at_ms| {
        let riding = ridden.borrow().iter().flatten().copied().collect();
        quoting.send_modify(|legs| *legs = Arc::new(merged(legs, read, at_ms, &riding)));
    })
}

pub(super) async fn ensure_execution(
    engine: &EngineState,
    execution: &mut Option<Execution>,
    pacer: &Pacer,
) -> Option<ExecutionChannels> {
    let day = match crate::market::ist_today() {
        Ok(day) => day,
        Err(error) => {
            eprintln!("the trading day is unreadable, so execution cannot recover: {error:#}");
            return None;
        }
    };
    if let Some(running) = execution.as_ref()
        && running.day == day
    {
        return Some(running.channels.clone());
    }

    let carried = match carried_into(&day).await {
        Ok(carried) => carried,
        Err(detail) => {
            eprintln!("execution for {day} will not open: {detail}");
            engine.execution_unrecoverable(&day, detail);
            return None;
        }
    };

    let (published, exposure) = watch::channel(Arc::new(Exposure::default()));
    let (quoting, quoted) = watch::channel(Arc::new(QuotedLegs::new()));
    let (riding, ridden) = watch::channel(Arc::new(Vec::new()));
    let riding = Arc::new(riding);
    let (commands, queue) = CommandLine::new(COMMAND_CAPACITY);
    let (updates, broker) = UpdateLine::new();
    let (staged, priced) = tokio::sync::mpsc::channel(COMMAND_CAPACITY);
    let reporting = engine.clone();
    let timing = engine.clone();
    let following = engine.clone();
    let agreeing = engine.clone();
    let gapping = engine.clone();
    drop(tokio::spawn(exact::run(
        ExactStage {
            client: reqwest::Client::new(),
            pacer: pacer.clone(),
            segment: ExchangeSegment::NseFno,
            timed: Arc::new(move |micros, riding| timing.quote_call_measured(micros, riding)),
            latest: Arc::new(move || following.latest_snapshot()),
            agreed: Arc::new(move |agreement| agreeing.agreed(agreement)),
            riders: riders_of(ridden.clone()),
            tracked: tracked_into(quoting, ridden),
            estimates: estimates_of(engine.margin_table().subscribe()),
            gapped: Arc::new(move |basis_points| gapping.margin_gapped(basis_points)),
        },
        (queue, staged),
        engine.spot_desk(),
        move |note| match note {
            exact::Note::Execution(detail) => reporting.note(EventKind::Execution, detail),
            exact::Note::Problem(detail) => reporting.note(EventKind::Problem, detail),
        },
    )));

    match Executioner::open(
        &day,
        journal_path(&day),
        venue_for(pacer),
        engine.authority(),
        published,
        carried,
    )
    .await
    {
        Ok((mut executioner, recovery)) => {
            println!("{}", recovery.describe());
            let card = engine
                .active_profile()
                .await
                .map(|profile| crate::common::fees::RateCard::of(&profile.tariffs));
            match executioner.reconcile(card).await {
                Ok(unresolved) => {
                    for detail in unresolved {
                        eprintln!("{detail}");
                        engine.note(EventKind::Problem, detail);
                    }
                }
                Err(error) => {
                    let detail = format!("the live boxes could not be read back: {error:#}");
                    eprintln!("{detail}");
                    engine.note(EventKind::Problem, detail);
                }
            }
            if recovery.carried > 0 {
                Notice::problem(
                    Topic::Execution,
                    "boxes were carried into today with exposure",
                )
                .fact("carried records", recovery.carried)
                .fact("open", recovery.open.len())
                .fact("unresolved", recovery.unresolved.len())
                .error(recovery.describe())
                .next("the Watcher works them like any open box once the feed is live")
                .send();
            }
            engine.execution_recovered(&recovery);
            engine.attach_execution(commands.clone(), updates);
            let observer = engine.clone();
            drop(tokio::spawn(run_executioner(
                executioner,
                (priced, broker),
                move |report| observer.execution_progress(report),
            )));
            let channels = ExecutionChannels {
                commands,
                exposure,
                quoted,
                riding,
            };
            *execution = Some(Execution {
                day,
                channels: channels.clone(),
            });
            Some(channels)
        }
        Err(error) => {
            let detail = format!("{error:#}");
            eprintln!("the execution journal for {day} could not be recovered: {detail}");
            engine.execution_unrecoverable(&day, detail);
            None
        }
    }
}
