use std::path::Path;
use std::sync::Arc;

use anyhow::Result;
use tokio::sync::watch;

use super::book::Book;
use super::boxes::BoxRecord;
use super::journal::{Damage, Journal};
use crate::margin::admission::Reservations;
use crate::strategy::box_math::BOX_LEGS;
use crate::strategy::money::{Money, format_rupees};

#[derive(Clone, Debug)]
pub(crate) struct HeldBox {
    pub(crate) intent: String,
    pub(crate) state: &'static str,
    pub(crate) margin: Money,
    pub(crate) filled_units: [u32; BOX_LEGS],
    pub(crate) requested_units: u32,
}

impl HeldBox {
    fn of(record: &BoxRecord) -> Self {
        Self {
            intent: record.intent().to_owned(),
            state: record.state.label(),
            margin: record.reserved,
            filled_units: std::array::from_fn(|at| record.legs[at].filled_units),
            requested_units: record.entry.quantity_units,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Recovery {
    pub(crate) day: String,
    pub(crate) records: usize,
    pub(crate) torn_tail: Option<String>,
    pub(crate) discarded_bytes: u64,
    pub(crate) open: Vec<HeldBox>,
    pub(crate) unresolved: Vec<HeldBox>,
    pub(crate) committed: Option<Money>,
}

impl Recovery {
    pub(crate) fn describe(&self) -> String {
        let held = self
            .committed
            .map_or_else(|| "an unreadable total".to_owned(), format_rupees);
        format!(
            "{} execution record(s) replayed for {}: {} open, {} unresolved, {held} of margin \
             still held",
            self.records,
            self.day,
            self.open.len(),
            self.unresolved.len()
        )
    }
}

#[derive(Debug)]
pub(crate) struct Holdings {
    reservations: watch::Sender<Arc<Reservations>>,
}

impl Holdings {
    pub(crate) async fn recover(day: &str, path: &Path) -> Result<(Self, Recovery)> {
        let (journal, replayed) = Journal::open(path.to_owned()).await?;
        let where_from = journal.path().display().to_string();
        drop(journal);

        let book = Book::replay(&replayed.records).map_err(|refusal| {
            anyhow::anyhow!(
                "{where_from} replays but does not reduce: {}",
                refusal.describe()
            )
        })?;
        let committed = book.reservations();

        let recovery = Recovery {
            day: day.to_owned(),
            records: replayed.records.len(),
            torn_tail: replayed.torn_tail.as_ref().map(Damage::describe),
            discarded_bytes: replayed.discarded_bytes,
            open: book.open().map(HeldBox::of).collect(),
            unresolved: book.unresolved().map(HeldBox::of).collect(),
            committed: committed.committed_total(),
        };

        let (reservations, _) = watch::channel(Arc::new(committed));
        Ok((Self { reservations }, recovery))
    }

    pub(crate) fn subscribe(&self) -> watch::Receiver<Arc<Reservations>> {
        self.reservations.subscribe()
    }
}

#[cfg(test)]
#[path = "../../tests/execution/holdings.rs"]
mod tests;
