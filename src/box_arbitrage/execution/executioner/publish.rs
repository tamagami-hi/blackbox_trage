use std::sync::Arc;

use super::Executioner;
use super::pending::Pending;
use crate::box_arbitrage::execution::boxes::{BoxRecord, BoxState};
use crate::box_arbitrage::execution::legs::LegRecord;
use crate::box_arbitrage::execution::orders::{EntryOrder, Exposure, HeldPosition, ResidualBox};
use crate::box_arbitrage::execution::records::Mode;
use crate::box_arbitrage::execution::share::UnconfirmedBox;
use crate::common::money::Money;

impl Executioner {
    fn unconfirmed(&self) -> Vec<UnconfirmedBox> {
        self.pending
            .iter()
            .filter_map(|(intent, pending)| match pending {
                Pending::Entry(order) => Some((self.book.get(intent)?, order)),
                Pending::Exit(_) | Pending::Unwind(_) => None,
            })
            .filter(|(held, _)| {
                held.legs.iter().any(LegRecord::working) || self.awaiting.contains(held.intent())
            })
            .map(|(held, order)| UnconfirmedBox {
                rewinding: self.rewinding.contains_key(held.intent()),
                awaiting_retry: self.awaiting.contains(held.intent()),
                retries: self.rounds_of(held.intent()),
                retry_paused_until_ms: self.paused_until(held.intent()),
                ..unconfirmed_of(held, order)
            })
            .collect()
    }

    pub(super) fn publish(&mut self) {
        self.exit_requested.retain(|intent| {
            self.book
                .get(intent)
                .is_some_and(|held| held.state == BoxState::Open)
        });
        let committed = self.book.reservations();
        self.stats.journal_records = self.journal.written();
        self.stats.committed = committed.committed_total();
        self.stats.realised = self.book.realised();
        self.stats.by_mode = crate::box_arbitrage::execution::tally::tallies_of(&self.book);
        self.stats.open_boxes = self.book.open().count();
        self.stats.unresolved_boxes = self.book.unresolved().count();
        self.stats.mode = self.session.mode();
        self.stats.fastest_round_trip_ms = self
            .book
            .iter()
            .filter(|held| held.state == BoxState::Closed)
            .filter_map(|held| {
                held.resolved_at_ms
                    .map(|at| at.saturating_sub(held.opened_at_ms))
            })
            .min();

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
            unsettled: self.unsettled(),
            exit_requested: self.exit_requested.clone(),
            held_legs: self.book.held_legs(),
            processed: self.processed,
            unconfirmed: self.unconfirmed(),
            resolved: self
                .book
                .iter()
                .filter(|held| {
                    matches!(
                        held.state,
                        BoxState::Closed | BoxState::Aborted | BoxState::Unwound
                    )
                })
                .count(),
            mode: self.session.mode(),
            orders_in_flight: self
                .book
                .iter()
                .filter(|held| held.state.holds_exposure() && held.entry.mode == Mode::Live)
                .map(|held| held.working_legs())
                .sum(),
            matched_updates: self
                .stats
                .broker_updates
                .saturating_sub(self.stats.broker_updates_unmatched),
            realised_log: self.book.realised_log_of(self.session.mode()),
            live: self
                .book
                .iter()
                .any(|held| held.state.holds_exposure() && held.entry.mode == Mode::Live),
            live_held: self
                .book
                .iter()
                .filter(|held| held.holds_margin() && held.entry.mode == Mode::Live)
                .try_fold(Money::ZERO, |held, record| held.add(record.reserved)),
            live_mid_way: self
                .book
                .iter()
                .any(|held| held.state.mid_way() && held.entry.mode == Mode::Live),
            reservations: Arc::new(committed),
            refuted: self.refuted.iter().copied().collect(),
            margin_held: self.margin_held.iter().cloned().collect(),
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
        opened_at_ms: held.opened_at_ms,
        mode: held.entry.mode,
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

fn unconfirmed_of(held: &BoxRecord, order: &EntryOrder) -> UnconfirmedBox {
    UnconfirmedBox {
        intent: Arc::from(held.intent()),
        security_ids: std::array::from_fn(|at| held.legs[at].intent.security_id),
        sides: std::array::from_fn(|at| held.legs[at].intent.side),
        quantity_units: held.entry.quantity_units,
        filled_units: std::array::from_fn(|at| held.legs[at].filled_units),
        turnover: std::array::from_fn(|at| held.legs[at].turnover),
        reference_turnover: std::array::from_fn(|at| {
            Money::from_units(held.legs[at].intent.reference_turnover_units)
        }),
        expected_net: Money::from_units(held.entry.expected_net_units),
        entry_gate: order.budgets.entry_gate,
        card: order.card,
        tick_units: order.quoting.tick_size_units,
        opened_at_ms: held.opened_at_ms,
        rewinding: false,
        awaiting_retry: false,
        retries: 0,
        retry_paused_until_ms: None,
    }
}
