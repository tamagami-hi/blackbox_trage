use super::{Book, accumulate};
use crate::box_arbitrage::execution::boxes::{
    BoxState, FinishedAttempt, Refusal, UnwindAttempt, exit_credit, filled_debit,
};
use crate::box_arbitrage::execution::legs::LegRecord;
use crate::box_arbitrage::execution::records::{BoxPhase, UnwindIntent, Unwound};
use crate::box_arbitrage::strategy::box_math::{BOX_LEGS, realised_net};
use crate::common::money::Money;

impl Book {
    pub(super) fn begin_unwind(&mut self, unwind: &UnwindIntent) -> Result<(), Refusal> {
        let held = self.expect(&unwind.intent)?;
        if !held.state.awaits_unwind() {
            return Err(Refusal::WrongState {
                intent: unwind.intent.clone(),
                state: held.state,
                wanted: "needs_intervention",
            });
        }
        if unwind.attempt <= held.unwind_attempts {
            return Err(Refusal::Inconsistent {
                intent: unwind.intent.clone(),
                detail: format!("unwind attempt {} does not advance", unwind.attempt),
            });
        }
        super::tracking::check_closes(&unwind.intent, &held.legs, &unwind.legs)?;
        let residual = held.residual_units();
        for (at, leg) in unwind.legs.iter().enumerate() {
            if leg.quantity_units > residual[at] {
                return Err(Refusal::Inconsistent {
                    intent: unwind.intent.clone(),
                    detail: format!(
                        "leg {at} would offset {} units against a residual of {}",
                        leg.quantity_units, residual[at]
                    ),
                });
            }
            if leg.side == held.legs[at].intent.side {
                return Err(Refusal::Inconsistent {
                    intent: unwind.intent.clone(),
                    detail: format!("leg {at} unwinds on the side it was opened on"),
                });
            }
            if leg.quantity_units > 0 && leg.limit_units <= 0 {
                return Err(Refusal::Inconsistent {
                    intent: unwind.intent.clone(),
                    detail: format!("leg {at} carries no usable limit price"),
                });
            }
        }
        if unwind.legs.iter().all(|leg| leg.quantity_units == 0) {
            return Err(Refusal::Inconsistent {
                intent: unwind.intent.clone(),
                detail: "the unwind offsets nothing".to_owned(),
            });
        }
        held.unwind_attempts = unwind.attempt;
        if let Some(previous) = held.unwind.take() {
            held.finished.push(FinishedAttempt {
                phase: BoxPhase::Unwind,
                attempt: previous.intent.attempt,
                legs: previous.legs,
            });
        }
        held.unwind = Some(UnwindAttempt {
            intent: unwind.clone(),
            legs: unwind.legs.map(LegRecord::planned),
        });
        held.state = BoxState::Unwinding;
        Ok(())
    }

    pub(super) fn finish_unwind(&mut self, at_ms: i64, event: &Unwound) -> Result<(), Refusal> {
        let held = self.expect(&event.intent)?;
        if held.state != BoxState::Unwinding {
            return Err(Refusal::WrongState {
                intent: event.intent.clone(),
                state: held.state,
                wanted: "unwinding",
            });
        }
        let inconsistent = |detail: String| Refusal::Inconsistent {
            intent: event.intent.clone(),
            detail,
        };
        let attempt = held
            .unwind
            .as_ref()
            .ok_or_else(|| inconsistent("there is no unwind attempt to close".to_owned()))?;
        if attempt.intent.attempt != event.attempt {
            return Err(inconsistent(format!(
                "attempt {} does not match the open attempt {}",
                event.attempt, attempt.intent.attempt
            )));
        }
        let offset: [u32; BOX_LEGS] = std::array::from_fn(|at| attempt.legs[at].filled_units);
        if offset != event.offset_units {
            return Err(inconsistent(format!(
                "the recorded offset {:?} does not match the fills, which give {offset:?}",
                event.offset_units
            )));
        }
        let credit = exit_credit(&attempt.legs)
            .ok_or_else(|| inconsistent("the unwind credit overflowed".to_owned()))?;
        if credit.units() != event.credit_units {
            return Err(inconsistent(format!(
                "the recorded credit {} does not match the fills, which give {}",
                event.credit_units,
                credit.units()
            )));
        }

        let mut settled_offset = [0_u32; BOX_LEGS];
        for (at, units) in offset.iter().enumerate() {
            settled_offset[at] = held.offset[at]
                .checked_add(*units)
                .ok_or_else(|| inconsistent(format!("leg {at} offset overflowed")))?;
        }
        let residual: [u32; BOX_LEGS] = std::array::from_fn(|at| {
            held.legs[at]
                .filled_units
                .saturating_sub(settled_offset[at])
        });
        if residual != event.residual_units {
            return Err(inconsistent(format!(
                "the recorded residual {:?} does not match the fills, which leave {residual:?}",
                event.residual_units
            )));
        }
        let credit_total = held
            .unwind_credit
            .add(credit)
            .ok_or_else(|| inconsistent("the unwind credit total overflowed".to_owned()))?;
        let charges_total = held
            .unwind_charges
            .add(Money::from_units(event.charges_units))
            .ok_or_else(|| inconsistent("the unwind charges total overflowed".to_owned()))?;

        let flat = residual.iter().all(|units| *units == 0);
        let realised = if flat {
            let debit = filled_debit(&held.legs)
                .ok_or_else(|| inconsistent("the partial entry debit overflowed".to_owned()))?;
            let charges = held
                .charges_incurred
                .add(charges_total)
                .ok_or_else(|| inconsistent("the incurred charges overflowed".to_owned()))?;
            let realised = realised_net(debit, credit_total, charges)
                .ok_or_else(|| inconsistent("the realised result overflowed".to_owned()))?;
            if event.realised_net_units != Some(realised.units()) {
                return Err(inconsistent(format!(
                    "the recorded realised net {:?} does not match the arithmetic, which gives {}",
                    event.realised_net_units,
                    realised.units()
                )));
            }
            Some(realised)
        } else {
            if event.realised_net_units.is_some() {
                return Err(inconsistent(
                    "a partial unwind cannot yet state a realised result".to_owned(),
                ));
            }
            None
        };
        let ledger = match realised {
            Some(realised) => Some(
                accumulate(self.realised, realised)
                    .ok_or_else(|| inconsistent("the realised ledger overflowed".to_owned()))?,
            ),
            None => None,
        };

        let held = self.expect(&event.intent)?;
        held.offset = settled_offset;
        held.unwind_credit = credit_total;
        held.unwind_charges = charges_total;
        if let Some(done) = held.unwind.take() {
            held.finished.push(FinishedAttempt {
                phase: BoxPhase::Unwind,
                attempt: done.intent.attempt,
                legs: done.legs,
            });
        }
        held.resolved_at_ms = Some(at_ms);
        if flat {
            held.state = BoxState::Unwound;
            held.reserved = Money::ZERO;
            held.realised = realised.map(|realised| (at_ms, realised));
        } else {
            held.state = BoxState::NeedsIntervention;
        }
        if let Some(ledger) = ledger {
            self.realised = ledger;
        }
        Ok(())
    }
}
