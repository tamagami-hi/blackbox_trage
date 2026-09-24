use std::collections::BTreeSet;
use std::sync::Arc;

use anyhow::Result;
use tokio::sync::{mpsc, watch};

use super::book::Book;
use super::boxes::{BoxRecord, BoxState};
use super::carry;
use super::driver::{EntryOutcome, Session, enter, exit, unwind};
use super::journal::{Journal, Replay};
use super::line::Ticketed;
use super::orders::{
    Command, EntryOrder, ExitOrder, Exposure, HeldPosition, ResidualBox, UnwindOrder,
};
use super::records::{Event, Intervention, Mode, Record};
use super::recovery::{HeldBox, Recovery};
use crate::control::{Authority, RunState};
use crate::margin::budget::Ledger;
use crate::metrics::latency::LegStage;
use crate::strategy::money::Money;

pub(crate) const COMMAND_CAPACITY: usize = 32;
const PUBLISHED_RESIDUAL: usize = 8;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct ExecutionStats {
    pub(crate) mode: Mode,
    pub(crate) entries_accepted: u64,
    pub(crate) entries_established: u64,
    pub(crate) entries_aborted: u64,
    pub(crate) entries_refused_duplicate: u64,
    pub(crate) exits_accepted: u64,
    pub(crate) exits_settled: u64,
    pub(crate) exits_refused_unknown: u64,
    pub(crate) unwinds_requested: u64,
    pub(crate) unwinds_accepted: u64,
    pub(crate) unwinds_flattened: u64,
    pub(crate) unwinds_refused_unknown: u64,
    pub(crate) commands_refused_stopped: u64,
    pub(crate) entries_refused_draining: u64,
    pub(crate) commands_refused_live_off: u64,
    pub(crate) journal_records: u64,
    pub(crate) failures: u64,
    pub(crate) open_boxes: usize,
    pub(crate) unresolved_boxes: usize,
    pub(crate) awaiting_unwind: usize,
    pub(crate) realised: Ledger,
    pub(crate) committed: Option<Money>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct ExecutionReport {
    pub(crate) stats: ExecutionStats,
    pub(crate) residual: Vec<ResidualBox>,
    pub(crate) open: Vec<HeldBox>,
    pub(crate) unresolved: Vec<HeldBox>,
    pub(crate) timings: Vec<(LegStage, u64)>,
    pub(crate) backend: Vec<u64>,
    pub(crate) established: Vec<u64>,
    pub(crate) faults: Vec<String>,
}

#[derive(Debug)]
pub(crate) struct Executioner {
    journal: Journal,
    book: Book,
    session: Session,
    authority: watch::Receiver<Authority>,
    exposure: watch::Sender<Arc<Exposure>>,
    requested: BTreeSet<Arc<str>>,
    processed: u64,
    stats: ExecutionStats,
    faults: Vec<String>,
}

impl Executioner {
    pub(crate) async fn open(
        day: &str,
        path: std::path::PathBuf,
        mode: Mode,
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
        let session = Session {
            day: day.to_owned(),
            mode,
            sequence: highest_sequence(&book, day),
            timings: Vec::new(),
            backend: Vec::new(),
            established: Vec::new(),
        };
        let mut owner = Self {
            journal,
            book,
            session,
            authority,
            exposure,
            requested: BTreeSet::new(),
            processed: 0,
            stats: ExecutionStats {
                mode,
                ..ExecutionStats::default()
            },
            faults: Vec::new(),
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
            stats: self.stats,
            residual: self
                .exposure
                .borrow()
                .residual
                .iter()
                .take(PUBLISHED_RESIDUAL)
                .cloned()
                .collect(),
            open: self.book.open().map(HeldBox::of).collect(),
            unresolved: self.book.unresolved().map(HeldBox::of).collect(),
        }
    }

    async fn take(&mut self, queued: Ticketed) {
        self.processed = queued.ticket;
        self.accept(queued.command).await;
    }

    async fn accept(&mut self, command: Command) {
        let began = std::time::Instant::now();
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
        };
        if let Err(error) = outcome {
            self.stats.failures += 1;
            eprintln!("the executioner could not finish a command: {error:#}");
            self.faults.push(format!("{error:#}"));
        }
        self.session.note_backend(began);
        self.publish();
    }

    fn state(&mut self) -> RunState {
        let authority = *self.authority.borrow_and_update();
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
        if self.session.mode == Mode::Live && !self.authority.borrow().live_permitted {
            self.stats.commands_refused_live_off += 1;
            return Some(Authority::LIVE_OFF);
        }
        None
    }

    async fn accept_entry(&mut self, order: &EntryOrder) -> Result<()> {
        if self
            .live_keys()
            .contains(order.proposal.identity.box_key.as_str())
        {
            self.stats.entries_refused_duplicate += 1;
            return Ok(());
        }
        self.stats.entries_accepted += 1;
        let (_, outcome) =
            enter(&mut self.journal, &mut self.book, &mut self.session, order).await?;
        match outcome {
            EntryOutcome::Established => {
                self.stats.entries_established += 1;
                if let Some(tick_at) = order.tick_at {
                    self.session.note_established(tick_at);
                }
            }
            EntryOutcome::Aborted { .. } => self.stats.entries_aborted += 1,
        }
        Ok(())
    }

    async fn accept_exit(&mut self, order: &ExitOrder) -> Result<()> {
        let Some(quantity) = self
            .book
            .get(order.intent.as_ref())
            .filter(|held| held.state == BoxState::Open)
            .and_then(|held| held.position)
            .map(|position| position.quantity)
        else {
            self.stats.exits_refused_unknown += 1;
            return Ok(());
        };
        self.stats.exits_accepted += 1;
        if exit(
            &mut self.journal,
            &mut self.book,
            quantity,
            order,
            &mut self.session,
        )
        .await?
        {
            self.stats.exits_settled += 1;
        } else {
            self.unfinished(order).await?;
        }
        Ok(())
    }

    async fn accept_unwind(&mut self, order: &UnwindOrder) -> Result<()> {
        let known = self
            .book
            .get(order.intent.as_ref())
            .is_some_and(|held| held.state.awaits_unwind());
        if !known {
            self.stats.unwinds_refused_unknown += 1;
            return Ok(());
        }
        self.stats.unwinds_accepted += 1;
        if unwind(&mut self.journal, &mut self.book, order, &mut self.session).await? {
            self.stats.unwinds_flattened += 1;
            self.requested.remove(order.intent.as_ref());
        }
        Ok(())
    }

    fn request_unwind(&mut self, intent: &str) {
        if self
            .book
            .get(intent)
            .is_some_and(|held| held.state.awaits_unwind())
        {
            self.requested.insert(Arc::from(intent));
            self.stats.unwinds_requested += 1;
        } else {
            self.stats.unwinds_refused_unknown += 1;
        }
    }

    async fn unfinished(&mut self, order: &ExitOrder) -> Result<()> {
        let intent = order.intent.as_ref();
        let charges = self
            .book
            .get(intent)
            .and_then(|held| held.exit.as_ref())
            .and_then(|attempt| {
                super::driver::charges_of(
                    &order.card,
                    attempt
                        .legs
                        .iter()
                        .map(|leg| (leg.intent.side, leg.turnover)),
                )
            })
            .ok_or_else(|| {
                anyhow::anyhow!("the charges on {intent}'s partial exit could not be priced")
            })?;
        super::driver::commit(
            &mut self.journal,
            &mut self.book,
            Event::Intervention(Intervention {
                intent: intent.to_owned(),
                detail: "the closing book could not fill every leg at its limit".to_owned(),
                exit_charges_units: charges.units(),
            }),
        )
        .await
        .map(|_| ())
    }

    fn live_keys(&self) -> BTreeSet<Arc<str>> {
        self.book
            .iter()
            .filter(|held| held.state.holds_exposure())
            .map(|held| Arc::from(held.entry.box_key.as_str()))
            .collect()
    }

    fn publish(&mut self) {
        let committed = self.book.reservations();
        self.stats.journal_records = self.journal.written();
        self.stats.committed = committed.committed_total();
        self.stats.realised = self.book.realised();
        self.stats.open_boxes = self.book.open().count();
        self.stats.unresolved_boxes = self.book.unresolved().count();

        let positions = self.book.open().filter_map(position_of).collect();
        let residual: Vec<ResidualBox> = self
            .book
            .iter()
            .filter(|held| held.state.awaits_unwind())
            .map(|held| residual_of(held, self.requested.contains(held.intent())))
            .collect();
        self.stats.awaiting_unwind = residual.len();
        let exposure = Exposure {
            positions,
            residual,
            live_keys: self.live_keys(),
            processed: self.processed,
            realised_log: self.book.realised_log(),
            live: self
                .book
                .iter()
                .any(|held| held.state.holds_exposure() && held.entry.mode == Mode::Live),
            reservations: Arc::new(committed),
        };
        self.exposure.send_replace(Arc::new(exposure));
    }
}

fn position_of(held: &BoxRecord) -> Option<HeldPosition> {
    Some(HeldPosition {
        intent: Arc::from(held.intent()),
        position: held.position?,
        security_ids: std::array::from_fn(|at| held.legs[at].intent.security_id),
        expiry_day: crate::market::clock::day_number_of(&held.entry.expiry).ok(),
    })
}

fn residual_of(held: &BoxRecord, requested: bool) -> ResidualBox {
    ResidualBox {
        intent: Arc::from(held.intent()),
        security_ids: std::array::from_fn(|at| held.legs[at].intent.security_id),
        opened_sides: std::array::from_fn(|at| held.legs[at].intent.side),
        residual_units: held.residual_units(),
        requested,
    }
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
    mut commands: mpsc::Receiver<Ticketed>,
    mut publish: impl FnMut(&ExecutionReport),
) {
    publish(&executioner.report());
    while let Some(queued) = commands.recv().await {
        executioner.take(queued).await;
        publish(&executioner.report());
    }
}

#[cfg(test)]
#[path = "../../tests/execution/executioner/mod.rs"]
mod tests;
