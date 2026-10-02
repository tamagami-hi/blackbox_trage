use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::Arc;

use anyhow::Result;
use tokio::sync::{mpsc, watch};

use super::book::Book;
use super::carry;
use super::driver::Session;
use super::fills::Trail;
use super::journal::{Journal, Replay};
use super::line::Ticketed;
use super::orders::{Because, Command, Exposure, MarginHeld, Refused, Refutation};
use super::records::{Mode, Record};
use super::recovery::{HeldBox, Recovery};
use super::rewind::RewindReason;
pub(crate) use super::stats::{ExecutionReport, ExecutionStats};
use super::throttle::OrderMeter;
use super::venue::{Placer, Venue};
use crate::control::{Authority, RunState};
use crate::dhan::orders::updates::OrderUpdate;
use crate::market::clock;

mod accept;
mod broker;
mod cycle;
mod pending;
mod publish;
mod reconcile;
mod retry;

pub(crate) const COMMAND_CAPACITY: usize = 32;
const PUBLISHED_RESIDUAL: usize = 8;
const REFUTATIONS_KEPT: usize = 256;

#[derive(Debug)]
pub(crate) struct Executioner {
    journal: Journal,
    book: Book,
    session: Session,
    authority: watch::Receiver<Authority>,
    exposure: watch::Sender<Arc<Exposure>>,
    requested: BTreeSet<Arc<str>>,
    exit_requested: BTreeSet<Arc<str>>,
    trails: BTreeMap<String, Trail>,
    pending: BTreeMap<String, pending::Pending>,
    withdrawn: BTreeSet<String>,
    rewinding: BTreeMap<String, RewindReason>,
    awaiting: BTreeSet<String>,
    retry_paused: BTreeMap<String, (u32, i64)>,
    cycles: BTreeMap<String, cycle::Cycle>,
    endings: BTreeMap<(String, usize), crate::box_arbitrage::execution::retry::Ending>,
    unpriced: Vec<(String, String)>,
    refuted: VecDeque<Refutation>,
    margin_held: VecDeque<MarginHeld>,
    processed: u64,
    stats: ExecutionStats,
    faults: Vec<String>,
    now_seconds: fn() -> i64,
}

impl Executioner {
    pub(crate) async fn open(
        day: &str,
        path: std::path::PathBuf,
        venue: Option<Arc<dyn Venue>>,
        authority: watch::Receiver<Authority>,
        exposure: watch::Sender<Arc<Exposure>>,
        carried: Vec<Record>,
    ) -> Result<(Self, Recovery)> {
        let (mut journal, replayed) = Journal::open(path).await?;
        let mut records = replayed.records.clone();
        for record in carry::missing(carried, &records) {
            records.push(journal.append(record.at_ms, record.event).await?);
        }
        let replayed = Replay {
            records,
            ..replayed
        };
        let book = Book::replay(&replayed.records).map_err(|refusal| {
            anyhow::anyhow!(
                "the execution journal will not reduce: {}",
                refusal.describe()
            )
        })?;
        let recovery = Recovery::of(day, &replayed, &book);
        let mut session = Session {
            day: day.to_owned(),
            placer: Placer::Paper,
            venue,
            sequence: highest_sequence(&book, day),
            timings: Vec::new(),
            backend: Vec::new(),
            established: Vec::new(),
            orders: OrderMeter::resumed(&replayed.records, clock::day_began_ms(day)?),
            order_seconds: Vec::new(),
            endings: Vec::new(),
            paper: crate::box_arbitrage::execution::paper::PaperBooks::default(),
        };
        session.follow(authority.borrow().live_permitted);
        let stats = ExecutionStats {
            mode: session.mode(),
            ..ExecutionStats::default()
        };
        let mut owner = Self {
            journal,
            book,
            session,
            authority,
            exposure,
            requested: BTreeSet::new(),
            exit_requested: BTreeSet::new(),
            trails: BTreeMap::new(),
            pending: BTreeMap::new(),
            withdrawn: BTreeSet::new(),
            rewinding: BTreeMap::new(),
            awaiting: BTreeSet::new(),
            retry_paused: BTreeMap::new(),
            cycles: BTreeMap::new(),
            endings: BTreeMap::new(),
            unpriced: Vec::new(),
            refuted: VecDeque::new(),
            margin_held: VecDeque::new(),
            processed: 0,
            stats,
            faults: Vec::new(),
            now_seconds: clock::now_seconds,
        };
        owner.publish();
        Ok((owner, recovery))
    }

    pub(crate) fn report(&mut self) -> ExecutionReport {
        ExecutionReport {
            timings: self.session.drain_timings(),
            backend: self.session.drain_backend(),
            established: self.session.drain_established(),
            faults: std::mem::take(&mut self.faults),
            orders_sent_seconds: self.session.drain_order_seconds(),
            stats: ExecutionStats {
                orders_today: self.session.orders.today(),
                orders_busiest_second: self.session.orders.busiest_second(),
                ..self.stats
            },
            residual: newest_residual(&self.exposure.borrow().residual),
            open: self.book.open().map(HeldBox::of).collect(),
            unresolved: self.book.unresolved().map(HeldBox::of).collect(),
            exit_requested: self
                .exit_requested
                .iter()
                .map(|intent| intent.to_string())
                .collect(),
        }
    }

    async fn take(&mut self, queued: Ticketed) {
        self.processed = queued.ticket;
        self.accept(queued.command).await;
    }

    fn follow_switch(&mut self) {
        let live_permitted = self.authority.borrow().live_permitted;
        if self.session.mode() != Mode::Live && !live_permitted {
            return;
        }
        self.session.follow(live_permitted);
        self.publish();
    }

    async fn accept(&mut self, command: Command) {
        let began = std::time::Instant::now();
        let live_permitted = self.authority.borrow().live_permitted;
        self.session.follow(live_permitted);
        if let Command::BrokerUpdate(update) = &command {
            let outcome = self.accept_update(update).await;
            self.conclude(began, outcome);
            return;
        }
        if let Command::MarginRefused(refusal) = &command {
            self.stats.entries_refused_exact_margin += 1;
            self.hold_margin(refusal.held.clone());
            eprintln!(
                "{} was refused before the executioner: its exact margin {} exceeds the {} of \
                 headroom it was admitted against",
                refusal.box_key,
                crate::common::money::format_rupees(refusal.exact),
                crate::common::money::format_rupees(refusal.headroom)
            );
            self.conclude(began, Ok(()));
            return;
        }
        if let Command::QuoteRefused(refusal) = &command {
            match (refusal.refused, refusal.because) {
                (Refused::Entry, Because::Price) => self.stats.entries_refused_quote += 1,
                (Refused::Entry, Because::Unquoted) => self.stats.entries_unquoted += 1,
                (Refused::Entry, Because::MarginUnmeasured) => {
                    self.stats.entries_margin_unmeasured += 1;
                }
                (Refused::Exit, Because::Price) => self.stats.exits_refused_quote += 1,
                (Refused::Exit, Because::Unquoted | Because::MarginUnmeasured) => {
                    self.stats.exits_unquoted += 1;
                }
            }
            eprintln!("{}", refusal.detail);
            self.refute(refusal.refutation);
            self.conclude(began, Ok(()));
            return;
        }
        if let Some(refusal) = self.refusal(&command) {
            eprintln!("{} for {}: {refusal}", command.label(), command.key());
            self.session.note_backend(began);
            self.publish();
            return;
        }
        let outcome = match command {
            Command::Enter(order) => self.accept_entry(&order).await,
            Command::Exit(order) => self.accept_exit(&order).await,
            Command::Unwind(order) => self.accept_unwind(&order).await,
            Command::RequestUnwind(intent) => {
                self.request_unwind(intent.as_ref());
                Ok(())
            }
            Command::RequestExit(intent) => {
                self.request_exit(intent.as_ref());
                Ok(())
            }
            Command::BrokerUpdate(update) => self.accept_update(&update).await,
            Command::Verify(intent) => self.verify(&intent).await,
            Command::Rewind(intent, reason) => self.rewind(&intent, reason).await,
            Command::Retry(order) => self.requoted(&order).await,
            Command::RetryPaused(paused) => self.pause_retry(&paused).await,
            Command::MarginRefused(_) | Command::QuoteRefused(_) => Ok(()),
        };
        self.conclude(began, outcome);
    }

    fn hold_margin(&mut self, held: MarginHeld) {
        self.margin_held
            .retain(|kept| !kept.names(&held.key, held.quantity_units));
        self.margin_held.push_back(held);
        while self.margin_held.len() > REFUTATIONS_KEPT {
            self.margin_held.pop_front();
        }
    }

    pub(super) fn refute(&mut self, refutation: Refutation) {
        self.refuted.retain(|held| {
            held.security_ids != refutation.security_ids || held.direction != refutation.direction
        });
        self.refuted.push_back(refutation);
        while self.refuted.len() > REFUTATIONS_KEPT {
            self.refuted.pop_front();
        }
    }

    fn conclude(&mut self, began: std::time::Instant, outcome: Result<()>) {
        if let Err(error) = outcome {
            self.stats.failures += 1;
            eprintln!("the executioner could not finish a command: {error:#}");
            self.faults.push(format!("{error:#}"));
        }
        self.session.note_backend(began);
        self.publish();
    }

    fn state(&self) -> RunState {
        let authority = *self.authority.borrow();
        let exposed = self.book.iter().any(|held| held.state.holds_exposure());
        let live_exposed = self
            .book
            .iter()
            .any(|held| held.state.holds_exposure() && held.entry.mode == Mode::Live);
        authority.state(exposed, live_exposed)
    }

    fn refusal(&mut self, command: &Command) -> Option<&'static str> {
        let killed = self.authority.borrow().killed;
        let state = self.state();
        let entry = matches!(command, Command::Enter(_));
        if !state.admits_exits() {
            self.stats.commands_refused_stopped += 1;
            return Some(if killed {
                Authority::KILLED
            } else {
                Authority::STOPPED
            });
        }
        if !entry {
            return None;
        }
        if !state.admits_entries() {
            self.stats.entries_refused_draining += 1;
            return Some(Authority::DRAINING);
        }
        None
    }

    pub(super) fn window_allows(&self, needed: usize, mode: Mode) -> bool {
        if mode == Mode::Paper {
            return true;
        }
        let closing = crate::box_arbitrage::strategy::box_math::BOX_LEGS
            * self
                .book
                .iter()
                .filter(|held| held.state.holds_exposure() && held.entry.mode == Mode::Live)
                .count();
        self.session.orders.room(std::time::Instant::now()) >= (needed + closing) as u64
    }

    pub(super) fn orders_spent(&mut self, needed: usize, mode: Mode) -> bool {
        if mode == Mode::Paper || self.session.orders.room_today() >= needed as u64 {
            return false;
        }
        self.stats.commands_refused_order_day += 1;
        true
    }
}

fn newest_residual(boxes: &[super::orders::ResidualBox]) -> Vec<super::orders::ResidualBox> {
    let mut newest: Vec<&super::orders::ResidualBox> = boxes.iter().collect();
    newest.sort_by(|left, right| right.intent.cmp(&left.intent));
    newest
        .into_iter()
        .take(PUBLISHED_RESIDUAL)
        .cloned()
        .collect()
}

fn highest_sequence(book: &Book, day: &str) -> u64 {
    book.iter()
        .filter(|held| held.intent().starts_with(day))
        .filter_map(|held| held.intent().rsplit_once('-'))
        .filter_map(|(_, tail)| tail.parse::<u64>().ok())
        .max()
        .unwrap_or(0)
}

pub(crate) async fn run(
    mut executioner: Executioner,
    inputs: (
        mpsc::Receiver<Ticketed>,
        mpsc::UnboundedReceiver<Box<OrderUpdate>>,
    ),
    mut publish: impl FnMut(ExecutionReport),
) {
    let (mut commands, mut updates) = inputs;
    publish(executioner.report());
    let mut switch = executioner.authority.clone();
    let mut updates_open = true;
    loop {
        tokio::select! {
            biased;
            changed = switch.changed() => {
                if changed.is_err() {
                    return;
                }
                executioner.follow_switch();
            }
            update = updates.recv(), if updates_open => match update {
                Some(update) => executioner.accept(Command::BrokerUpdate(update)).await,
                None => updates_open = false,
            },
            queued = commands.recv() => {
                let Some(queued) = queued else {
                    return;
                };
                executioner.take(queued).await;
            }
        }
        publish(executioner.report());
    }
}

#[cfg(test)]
#[path = "../../../../tests/box_arbitrage/execution/executioner/mod.rs"]
mod tests;
