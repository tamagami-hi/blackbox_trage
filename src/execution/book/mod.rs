use std::collections::BTreeMap;

use super::boxes::{
    BoxRecord, BoxState, ExitAttempt, Refusal, UnwindAttempt, check_legs, exit_credit, fault_of,
    filled_debit,
};
use super::legs::LegRecord;
use super::records::{Aborted, BoxPhase, Established, Event, ExitIntent, Fill, Record, Settled};
use crate::margin::admission::Reservations;
use crate::margin::budget::Ledger;
use crate::strategy::box_math::{BOX_LEGS, OpenBox, realised_net};
use crate::strategy::money::{Money, Quantity};

mod intervention;
mod tracking;
mod unwind;

#[derive(Clone, Debug, Default)]
pub(crate) struct Book {
    boxes: BTreeMap<String, BoxRecord>,
    sequence: Vec<String>,
    realised: Ledger,
}

impl Book {
    pub(crate) fn replay(records: &[Record]) -> Result<Self, Refusal> {
        let mut book = Self::default();
        for record in records {
            book.apply(record)?;
        }
        Ok(book)
    }

    pub(crate) fn get(&self, intent: &str) -> Option<&BoxRecord> {
        self.boxes.get(intent)
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = &BoxRecord> {
        self.sequence
            .iter()
            .filter_map(|intent| self.boxes.get(intent))
    }

    pub(crate) fn open(&self) -> impl Iterator<Item = &BoxRecord> {
        self.iter().filter(|held| held.state == BoxState::Open)
    }

    pub(crate) fn unresolved(&self) -> impl Iterator<Item = &BoxRecord> {
        self.iter()
            .filter(|held| held.state != BoxState::Open && held.state.holds_exposure())
    }

    pub(crate) fn held_legs(&self) -> BTreeMap<i32, String> {
        self.iter()
            .filter(|held| held.state.holds_exposure())
            .flat_map(|held| {
                held.legs
                    .iter()
                    .map(|leg| (leg.intent.security_id, held.entry.expiry.clone()))
            })
            .collect()
    }

    pub(crate) fn realised_log(&self) -> Vec<(i64, Money)> {
        self.iter().filter_map(|held| held.realised).collect()
    }

    pub(crate) const fn realised(&self) -> Ledger {
        self.realised
    }

    pub(crate) fn reservations(&self) -> Reservations {
        let mut held = Reservations::default();
        for record in self.iter().filter(|record| record.holds_margin()) {
            held.reserve(record.intent(), record.reserved);
        }
        held
    }

    pub(crate) fn matches(&self, other: &Self) -> bool {
        let left: Vec<_> = self.iter().collect();
        let right: Vec<_> = other.iter().collect();
        left.len() == right.len()
            && left.iter().zip(&right).all(|(one, two)| {
                one.intent() == two.intent()
                    && one.state == two.state
                    && one.position == two.position
                    && one.reserved == two.reserved
                    && one.offset == two.offset
                    && one.charges_incurred == two.charges_incurred
                    && one.unwind_attempts == two.unwind_attempts
                    && one.unwind_credit == two.unwind_credit
                    && one.unwind_charges == two.unwind_charges
                    && one.resolved_at_ms == two.resolved_at_ms
                    && one.legs.iter().zip(&two.legs).all(same_leg)
                    && same_exit(one.exit.as_ref(), two.exit.as_ref())
                    && same_unwind(one.unwind.as_ref(), two.unwind.as_ref())
            })
            && self.realised() == other.realised()
            && self.reservations().committed_total() == other.reservations().committed_total()
    }

    pub(crate) fn apply(&mut self, record: &Record) -> Result<(), Refusal> {
        match &record.event {
            Event::EntryIntent(entry) => self.open_box(record.at_ms, entry),
            Event::ExitIntent(exit) => self.begin_exit(exit),
            Event::Dispatched(event) => {
                self.check_dispatch(event)?;
                let margin = self.margin_at_dispatch(&event.intent, event.phase)?;
                let first = self
                    .leg(&event.intent, event.phase, event.leg)?
                    .dispatch(record.at_ms, &event.correlation)
                    .map_err(|fault| fault_of(&event.intent, event.leg, fault))?;
                if first && event.phase == BoxPhase::Entry {
                    self.reserve(&event.intent, margin);
                }
                Ok(())
            }
            Event::Acknowledged(event) => {
                self.check_acknowledgement(event)?;
                let held = self.leg(&event.intent, event.phase, event.leg)?;
                held.acknowledge(record.at_ms, &event.broker_ref)
                    .map_err(|fault| fault_of(&event.intent, event.leg, fault))
            }
            Event::Fill(event) => self.fill(event),
            Event::Rejected(event) => {
                let held = self.leg(&event.intent, event.phase, event.leg)?;
                held.reject(&event.detail)
                    .map_err(|fault| fault_of(&event.intent, event.leg, fault))
            }
            Event::Cancelled(event) => {
                self.leg(&event.intent, event.phase, event.leg)?.cancel();
                Ok(())
            }
            Event::Established(event) => self.establish(record.at_ms, event),
            Event::Aborted(event) => self.abort(record.at_ms, event),
            Event::Settled(event) => self.settle(record.at_ms, event),
            Event::UnwindIntent(event) => self.begin_unwind(event),
            Event::Unwound(event) => self.finish_unwind(record.at_ms, event),
            Event::Intervention(event) => self.intervene(event),
        }
    }

    fn open_box(&mut self, at_ms: i64, entry: &super::records::EntryIntent) -> Result<(), Refusal> {
        if self.boxes.contains_key(&entry.intent) {
            return Err(Refusal::DuplicateIntent(entry.intent.clone()));
        }
        check_legs(&entry.intent, &entry.legs, entry.quantity_units)?;
        tracking::check_distinct_contracts(&entry.intent, &entry.legs)?;
        self.sequence.push(entry.intent.clone());
        self.boxes
            .insert(entry.intent.clone(), BoxRecord::opened(at_ms, entry));
        Ok(())
    }

    fn begin_exit(&mut self, exit: &ExitIntent) -> Result<(), Refusal> {
        let held = self.expect(&exit.intent)?;
        if held.state != BoxState::Open {
            return Err(Refusal::WrongState {
                intent: exit.intent.clone(),
                state: held.state,
                wanted: "open",
            });
        }
        check_legs(&exit.intent, &exit.legs, held.entry.quantity_units)?;
        tracking::check_closes(&exit.intent, &held.legs, &exit.legs)?;
        if let Some(previous) = &held.exit
            && previous.intent.attempt >= exit.attempt
        {
            return Err(Refusal::Inconsistent {
                intent: exit.intent.clone(),
                detail: format!("exit attempt {} does not advance", exit.attempt),
            });
        }
        held.exit = Some(ExitAttempt {
            intent: exit.clone(),
            legs: exit.legs.map(LegRecord::planned),
        });
        held.state = BoxState::Closing;
        Ok(())
    }

    fn fill(&mut self, event: &Fill) -> Result<(), Refusal> {
        let held = self.leg(&event.intent, event.phase, event.leg)?;
        held.fill(&event.fill_id, event.price_units, event.quantity_units)
            .map(|_| ())
            .map_err(|fault| fault_of(&event.intent, event.leg, fault))
    }

    fn establish(&mut self, at_ms: i64, event: &Established) -> Result<(), Refusal> {
        let held = self.expect(&event.intent)?;
        if held.state != BoxState::Establishing {
            return Err(Refusal::WrongState {
                intent: event.intent.clone(),
                state: held.state,
                wanted: "establishing",
            });
        }
        let inconsistent = |detail: String| Refusal::Inconsistent {
            intent: event.intent.clone(),
            detail,
        };
        if !BoxRecord::all_filled(&held.legs) {
            return Err(inconsistent(
                "not every entry leg is fully filled".to_owned(),
            ));
        }
        let debit = filled_debit(&held.legs)
            .ok_or_else(|| inconsistent("the filled debit overflowed".to_owned()))?;
        if debit.units() != event.filled_debit_units {
            return Err(inconsistent(format!(
                "the recorded debit {} does not match the fills, which give {}",
                event.filled_debit_units,
                debit.units()
            )));
        }
        let quantity = Quantity::from_units(held.entry.quantity_units)
            .ok_or_else(|| inconsistent("the box quantity is unusable".to_owned()))?;
        held.position = Some(OpenBox {
            direction: held.entry.direction,
            width_units: held.entry.width_units,
            quantity,
            filled_debit: debit,
            gross_edge_at_entry: Money::from_units(event.gross_edge_units),
            expected_net_at_entry: Money::from_units(event.expected_net_units),
            entry_charges_incurred: Money::from_units(event.entry_charges_units),
        });
        held.charges_incurred = Money::from_units(event.entry_charges_units);
        held.state = BoxState::Open;
        held.resolved_at_ms = Some(at_ms);
        Ok(())
    }

    fn abort(&mut self, at_ms: i64, event: &Aborted) -> Result<(), Refusal> {
        let held = self.expect(&event.intent)?;
        if held.state != BoxState::Establishing {
            return Err(Refusal::WrongState {
                intent: event.intent.clone(),
                state: held.state,
                wanted: "establishing",
            });
        }
        let confirmed: [u32; BOX_LEGS] = std::array::from_fn(|at| held.legs[at].filled_units);
        if confirmed != event.residual_units {
            return Err(Refusal::ResidualMismatch {
                intent: event.intent.clone(),
            });
        }
        held.detail = Some(event.detail.clone());
        held.charges_incurred = Money::from_units(event.charges_units);
        held.resolved_at_ms = Some(at_ms);
        if confirmed.iter().all(|units| *units == 0) {
            held.state = BoxState::Aborted;
            held.reserved = Money::ZERO;
        } else {
            held.state = BoxState::NeedsIntervention;
        }
        Ok(())
    }

    fn settle(&mut self, at_ms: i64, event: &Settled) -> Result<(), Refusal> {
        let held = self.expect(&event.intent)?;
        if held.state != BoxState::Closing {
            return Err(Refusal::WrongState {
                intent: event.intent.clone(),
                state: held.state,
                wanted: "closing",
            });
        }
        let inconsistent = |detail: String| Refusal::Inconsistent {
            intent: event.intent.clone(),
            detail,
        };
        let attempt = held
            .exit
            .as_ref()
            .ok_or_else(|| inconsistent("there is no exit attempt to settle".to_owned()))?;
        if !BoxRecord::all_filled(&attempt.legs) {
            return Err(inconsistent(
                "not every closing leg is fully filled".to_owned(),
            ));
        }
        let credit = exit_credit(&attempt.legs)
            .ok_or_else(|| inconsistent("the closing credit overflowed".to_owned()))?;
        if credit.units() != event.exit_credit_units {
            return Err(inconsistent(format!(
                "the recorded credit {} does not match the fills, which give {}",
                event.exit_credit_units,
                credit.units()
            )));
        }
        let position = held
            .position
            .ok_or_else(|| inconsistent("the box was never established".to_owned()))?;
        let realised = realised_net(
            position.filled_debit,
            credit,
            Money::from_units(event.charges_incurred_units),
        )
        .ok_or_else(|| inconsistent("the realised result overflowed".to_owned()))?;
        if realised.units() != event.realised_net_units {
            return Err(inconsistent(format!(
                "the recorded realised net {} does not match the arithmetic, which gives {}",
                event.realised_net_units,
                realised.units()
            )));
        }
        let ledger = accumulate(self.realised, realised)
            .ok_or_else(|| inconsistent("the realised ledger overflowed".to_owned()))?;

        let held = self.expect(&event.intent)?;
        held.state = BoxState::Closed;
        held.settled = Some(event.clone());
        held.realised = Some((at_ms, realised));
        held.reserved = Money::ZERO;
        held.resolved_at_ms = Some(at_ms);
        self.realised = ledger;
        Ok(())
    }

    fn margin_at_dispatch(&self, intent: &str, phase: BoxPhase) -> Result<Money, Refusal> {
        let held = self
            .boxes
            .get(intent)
            .ok_or_else(|| Refusal::UnknownIntent(intent.to_owned()))?;
        match phase {
            BoxPhase::Entry => Ok(Money::from_units(held.entry.margin_units)),
            BoxPhase::Exit | BoxPhase::Unwind => Ok(held.reserved),
        }
    }

    fn reserve(&mut self, intent: &str, margin: Money) {
        if let Some(held) = self.boxes.get_mut(intent)
            && held.reserved == Money::ZERO
        {
            held.reserved = margin;
        }
    }

    pub(super) fn expect(&mut self, intent: &str) -> Result<&mut BoxRecord, Refusal> {
        self.boxes
            .get_mut(intent)
            .ok_or_else(|| Refusal::UnknownIntent(intent.to_owned()))
    }

    fn leg(
        &mut self,
        intent: &str,
        phase: BoxPhase,
        leg: usize,
    ) -> Result<&mut LegRecord, Refusal> {
        let held = self.expect(intent)?;
        let state = held.state;
        let legs = held.phase_legs(phase).ok_or(Refusal::WrongState {
            intent: intent.to_owned(),
            state,
            wanted: "closing",
        })?;
        legs.get_mut(leg).ok_or(Refusal::UnknownLeg {
            intent: intent.to_owned(),
            leg,
        })
    }
}

fn same_leg((one, two): (&LegRecord, &LegRecord)) -> bool {
    one.filled_units == two.filled_units
        && one.turnover == two.turnover
        && one.status() == two.status()
}

fn same_unwind(one: Option<&UnwindAttempt>, two: Option<&UnwindAttempt>) -> bool {
    match (one, two) {
        (None, None) => true,
        (Some(left), Some(right)) => {
            left.intent == right.intent && left.legs.iter().zip(&right.legs).all(same_leg)
        }
        _ => false,
    }
}

fn same_exit(one: Option<&ExitAttempt>, two: Option<&ExitAttempt>) -> bool {
    match (one, two) {
        (None, None) => true,
        (Some(left), Some(right)) => {
            left.intent == right.intent && left.legs.iter().zip(&right.legs).all(same_leg)
        }
        _ => false,
    }
}

pub(super) fn accumulate(ledger: Ledger, realised: Money) -> Option<Ledger> {
    ledger.with(realised)
}

#[cfg(test)]
#[path = "../../../tests/execution/book.rs"]
mod tests;
