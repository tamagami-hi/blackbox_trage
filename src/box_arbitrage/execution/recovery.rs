use super::book::Book;
use super::boxes::BoxRecord;
use super::journal::{Damage, Replay};
use super::records::MarginBasis;
use crate::box_arbitrage::strategy::box_math::BOX_LEGS;
use crate::common::money::{Money, format_rupees};

#[derive(Clone, Debug)]
pub(crate) struct HeldBox {
    pub(crate) intent: String,
    pub(crate) state: &'static str,
    pub(crate) margin: Money,
    pub(crate) cached: Option<Money>,
    pub(crate) exact: Option<Money>,
    pub(crate) filled_units: [u32; BOX_LEGS],
    pub(crate) requested_units: u32,
}

impl HeldBox {
    pub(super) fn of(record: &BoxRecord) -> Self {
        Self {
            intent: record.intent().to_owned(),
            state: record.state.label(),
            margin: record.reserved,
            cached: record
                .entry
                .cached_margin_units
                .as_deref()
                .map(|units| Money::from_units(*units)),
            exact: (record.entry.margin_basis == MarginBasis::Exact)
                .then(|| Money::from_units(record.entry.margin_units)),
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
    pub(crate) carried: usize,
}

impl Recovery {
    pub(crate) fn of(day: &str, replayed: &Replay, book: &Book) -> Self {
        Self {
            day: day.to_owned(),
            records: replayed.records.len(),
            torn_tail: replayed.torn_tail.as_ref().map(Damage::describe),
            discarded_bytes: replayed.discarded_bytes,
            open: book.open().map(HeldBox::of).collect(),
            unresolved: book.unresolved().map(HeldBox::of).collect(),
            committed: book.reservations().committed_total(),
            carried: super::carry::boxes(&replayed.records, day),
        }
    }

    pub(crate) fn describe(&self) -> String {
        let held = self
            .committed
            .map_or_else(|| "an unreadable total".to_owned(), format_rupees);
        let carried = if self.carried == 0 {
            String::new()
        } else {
            format!(
                "; {} box(es) were still open at the last close and are carried into {}",
                self.carried, self.day
            )
        };
        format!(
            "{} execution record(s) replayed for {}: {} open, {} unresolved, {held} of margin \
             still held{carried}",
            self.records,
            self.day,
            self.open.len(),
            self.unresolved.len()
        )
    }
}
