use std::collections::BTreeSet;
use std::sync::Arc;

use anyhow::Result;

use super::Executioner;
use super::pending::Pending;
use crate::box_arbitrage::execution::boxes::BoxState;
use crate::box_arbitrage::execution::driver::{enter, exit, unwind};
use crate::box_arbitrage::execution::line::pair_of;
use crate::box_arbitrage::execution::orders::{EntryOrder, ExitOrder, UnwindOrder};
use crate::box_arbitrage::execution::records::{Event, Intervention, Mode};
use crate::box_arbitrage::strategy::box_math::BOX_LEGS;

impl Executioner {
    pub(super) async fn accept_entry(&mut self, order: &EntryOrder) -> Result<()> {
        let box_key = order.proposal.identity.box_key.as_str();
        let pair = pair_of(box_key);
        if self
            .live_keys()
            .iter()
            .any(|live| live.as_ref() == box_key || (pair.is_some() && pair_of(live) == pair))
        {
            self.stats.entries_refused_duplicate += 1;
            return Ok(());
        }
        if self
            .unsettled()
            .contains(order.proposal.identity.symbol.as_str())
        {
            self.stats.entries_refused_unsettled += 1;
            return Ok(());
        }
        if self.session.mode() == Mode::Live
            && order.proposal.identity.stock_option
            && !order.execution.stock_options_live
        {
            self.stats.entries_refused_stock_option += 1;
            return Ok(());
        }
        if self.orders_spent(2 * BOX_LEGS, self.session.mode()) {
            return Ok(());
        }
        if !self.window_allows(2 * BOX_LEGS, self.session.mode()) {
            self.stats.entries_refused_order_window += 1;
            return Ok(());
        }
        self.stats.entries_accepted += 1;
        let (identifier, outcome) =
            enter(&mut self.journal, &mut self.book, &mut self.session, order).await?;
        self.collect_endings();
        match outcome {
            Some(outcome) => self.entered(&identifier, order, outcome),
            None => {
                self.pending
                    .insert(identifier.clone(), Pending::Entry(Box::new(order.clone())));
                self.settle(&identifier).await?;
            }
        }
        Ok(())
    }

    pub(super) async fn accept_exit(&mut self, order: &ExitOrder) -> Result<()> {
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
        if self.orders_spent(BOX_LEGS, self.mode_of(order.intent.as_ref())) {
            return Ok(());
        }
        self.stats.exits_accepted += 1;
        match exit(
            &mut self.journal,
            &mut self.book,
            quantity,
            order,
            &mut self.session,
        )
        .await?
        {
            Some(true) => self.stats.exits_settled += 1,
            Some(false) => self.unfinished(order).await?,
            None => {
                self.pending.insert(
                    order.intent.to_string(),
                    Pending::Exit(Box::new(order.clone())),
                );
            }
        }
        Ok(())
    }

    pub(super) async fn accept_unwind(&mut self, order: &UnwindOrder) -> Result<()> {
        let known = self
            .book
            .get(order.intent.as_ref())
            .is_some_and(|held| held.state.awaits_unwind());
        if !known {
            self.stats.unwinds_refused_unknown += 1;
            return Ok(());
        }
        if self.orders_spent(BOX_LEGS, self.mode_of(order.intent.as_ref())) {
            return Ok(());
        }
        self.stats.unwinds_accepted += 1;
        match unwind(&mut self.journal, &mut self.book, order, &mut self.session).await? {
            Some(true) => {
                self.stats.unwinds_flattened += 1;
                self.requested.remove(order.intent.as_ref());
            }
            Some(false) => {}
            None => {
                self.pending.insert(
                    order.intent.to_string(),
                    Pending::Unwind(Box::new(order.clone())),
                );
            }
        }
        Ok(())
    }

    pub(super) fn request_unwind(&mut self, intent: &str) {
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

    pub(super) fn request_exit(&mut self, intent: &str) {
        let Some(held) = self.book.get(intent) else {
            self.stats.exits_refused_request += 1;
            eprintln!("{intent} cannot be exited by hand: no such box is on the book");
            return;
        };
        if held.state != BoxState::Open {
            self.stats.exits_refused_request += 1;
            eprintln!(
                "{intent} cannot be exited by hand: it is {}, not open",
                held.state.label()
            );
            return;
        }
        if held.exit.is_some() || self.pending.contains_key(intent) {
            self.stats.exits_refused_request += 1;
            eprintln!("{intent} cannot be exited by hand: an exit is already in flight");
            return;
        }
        self.exit_requested.insert(Arc::from(intent));
        self.stats.exits_requested += 1;
    }

    pub(super) async fn unfinished(&mut self, order: &ExitOrder) -> Result<()> {
        let intent = order.intent.as_ref();
        let charges = self
            .book
            .get(intent)
            .and_then(|held| held.exit.as_ref())
            .and_then(|attempt| {
                crate::box_arbitrage::execution::driver::charges_of(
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
        crate::box_arbitrage::execution::driver::commit(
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

    pub(super) fn unsettled(&self) -> BTreeSet<Arc<str>> {
        self.book
            .iter()
            .filter(|held| held.state.mid_way() || self.pending.contains_key(held.intent()))
            .map(|held| Arc::from(held.entry.symbol.as_str()))
            .collect()
    }

    pub(super) fn live_keys(&self) -> BTreeSet<Arc<str>> {
        self.book
            .iter()
            .filter(|held| held.state.holds_exposure())
            .map(|held| Arc::from(held.entry.box_key.as_str()))
            .collect()
    }
}
