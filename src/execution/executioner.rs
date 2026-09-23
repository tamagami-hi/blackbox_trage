use std::collections::BTreeSet;
use std::sync::Arc;

use anyhow::Result;
use tokio::sync::{mpsc, watch};

use super::book::Book;
use super::boxes::{BoxRecord, BoxState};
use super::driver::{EntryOutcome, Session, enter, exit};
use super::journal::Journal;
use super::orders::{Command, EntryOrder, ExitOrder, Exposure, HeldPosition};
use super::records::{Event, Intervention, Mode};
use super::recovery::Recovery;
use crate::margin::admission::Reservations;
use crate::margin::budget::Ledger;
use crate::strategy::money::Money;

pub(crate) const COMMAND_CAPACITY: usize = 32;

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
    pub(crate) journal_records: u64,
    pub(crate) failures: u64,
    pub(crate) open_boxes: usize,
    pub(crate) unresolved_boxes: usize,
    pub(crate) realised: Ledger,
    pub(crate) committed: Option<Money>,
}

#[derive(Debug)]
pub(crate) struct Executioner {
    journal: Journal,
    book: Book,
    session: Session,
    reservations: watch::Sender<Arc<Reservations>>,
    exposure: watch::Sender<Arc<Exposure>>,
    stats: ExecutionStats,
}

impl Executioner {
    pub(crate) async fn open(
        day: &str,
        path: std::path::PathBuf,
        mode: Mode,
        reservations: watch::Sender<Arc<Reservations>>,
        exposure: watch::Sender<Arc<Exposure>>,
    ) -> Result<(Self, Recovery)> {
        let (journal, replayed) = Journal::open(path).await?;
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
            sequence: highest_sequence(&book),
        };
        let mut owner = Self {
            journal,
            book,
            session,
            reservations,
            exposure,
            stats: ExecutionStats {
                mode,
                ..ExecutionStats::default()
            },
        };
        owner.publish();
        Ok((owner, recovery))
    }

    pub(crate) const fn stats(&self) -> ExecutionStats {
        self.stats
    }

    async fn accept(&mut self, command: Command) {
        let outcome = match command {
            Command::Enter(order) => self.accept_entry(&order).await,
            Command::Exit(order) => self.accept_exit(&order).await,
        };
        if let Err(error) = outcome {
            self.stats.failures += 1;
            eprintln!("the executioner could not finish a command: {error:#}");
        }
        self.publish();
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
            EntryOutcome::Established => self.stats.entries_established += 1,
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
        if exit(&mut self.journal, &mut self.book, quantity, order).await? {
            self.stats.exits_settled += 1;
        } else {
            self.unfinished(order.intent.as_ref()).await?;
        }
        Ok(())
    }

    async fn unfinished(&mut self, intent: &str) -> Result<()> {
        super::driver::commit(
            &mut self.journal,
            &mut self.book,
            Event::Intervention(Intervention {
                intent: intent.to_owned(),
                detail: "the closing book could not fill every leg at its limit".to_owned(),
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
        let exposure = Exposure {
            positions,
            live_keys: self.live_keys(),
        };
        self.reservations.send_replace(Arc::new(committed));
        self.exposure.send_replace(Arc::new(exposure));
    }
}

fn position_of(held: &BoxRecord) -> Option<HeldPosition> {
    Some(HeldPosition {
        intent: Arc::from(held.intent()),
        position: held.position?,
        security_ids: std::array::from_fn(|at| held.legs[at].intent.security_id),
    })
}

fn highest_sequence(book: &Book) -> u64 {
    book.iter()
        .filter_map(|held| held.intent().rsplit_once('-'))
        .filter_map(|(_, tail)| tail.parse::<u64>().ok())
        .max()
        .unwrap_or(0)
}

pub(crate) async fn run(
    mut executioner: Executioner,
    mut commands: mpsc::Receiver<Command>,
    mut report: impl FnMut(ExecutionStats),
) {
    report(executioner.stats());
    while let Some(command) = commands.recv().await {
        executioner.accept(command).await;
        report(executioner.stats());
    }
}

#[cfg(test)]
#[path = "../../tests/execution/executioner.rs"]
mod tests;
