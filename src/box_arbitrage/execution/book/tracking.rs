use super::super::boxes::Refusal;
use super::super::legs::LegRecord;
use super::super::records::{Acknowledged, BoxPhase, Dispatched, LegIntent, correlation};
use super::Book;
use crate::box_arbitrage::strategy::box_math::BOX_LEGS;

pub(super) fn check_distinct_contracts(
    intent: &str,
    legs: &[LegIntent; BOX_LEGS],
) -> Result<(), Refusal> {
    for (at, leg) in legs.iter().enumerate() {
        if let Some(earlier) = legs[..at]
            .iter()
            .position(|other| other.security_id == leg.security_id)
        {
            return Err(Refusal::Inconsistent {
                intent: intent.to_owned(),
                detail: format!(
                    "legs {earlier} and {at} both name contract {}, but a box holds four \
                     different contracts",
                    leg.security_id
                ),
            });
        }
    }
    Ok(())
}

pub(super) fn check_closes(
    intent: &str,
    opened: &[LegRecord; BOX_LEGS],
    closing: &[LegIntent; BOX_LEGS],
) -> Result<(), Refusal> {
    for (at, (open, close)) in opened.iter().zip(closing).enumerate() {
        let detail = if close.security_id != open.intent.security_id {
            format!(
                "leg {at} would trade contract {}, but the box holds {} there, so the order \
                 would open a new position instead of closing this one",
                close.security_id, open.intent.security_id
            )
        } else if close.role != open.intent.role {
            format!("leg {at} closes a different role from the one it opened")
        } else if close.side == open.intent.side {
            format!("leg {at} closes on the side it was opened on")
        } else {
            continue;
        };
        return Err(Refusal::Inconsistent {
            intent: intent.to_owned(),
            detail,
        });
    }
    Ok(())
}

impl Book {
    fn attempt_of(&self, intent: &str, phase: BoxPhase) -> Result<u32, Refusal> {
        let held = self
            .boxes
            .get(intent)
            .ok_or_else(|| Refusal::UnknownIntent(intent.to_owned()))?;
        let attempt = match phase {
            BoxPhase::Entry => Some(held.entry_round),
            BoxPhase::Exit => held.exit.as_ref().map(|attempt| attempt.intent.attempt),
            BoxPhase::Unwind => held.unwind.as_ref().map(|attempt| attempt.intent.attempt),
        };
        attempt.ok_or(Refusal::WrongState {
            intent: intent.to_owned(),
            state: held.state,
            wanted: phase.label(),
        })
    }

    pub(super) fn check_dispatch(&self, event: &Dispatched) -> Result<u32, Refusal> {
        let attempt = self.attempt_of(&event.intent, event.phase)?;
        let expected = correlation(&event.intent, event.phase, attempt, event.leg);
        if event.correlation == expected {
            return Ok(attempt);
        }
        let next = attempt.saturating_add(1);
        if event.phase == BoxPhase::Entry
            && event.correlation == correlation(&event.intent, event.phase, next, event.leg)
        {
            return Ok(next);
        }
        Err(Refusal::Inconsistent {
            intent: event.intent.clone(),
            detail: format!(
                "leg {} was dispatched as {}, but the id derived for it is {expected}, so a \
                 lost order could not be found again by its correlation id",
                event.leg, event.correlation
            ),
        })
    }

    pub(super) fn check_acknowledgement(&self, event: &Acknowledged) -> Result<(), Refusal> {
        for held in self.boxes.values() {
            let phases = [
                (BoxPhase::Entry, Some(&held.legs)),
                (
                    BoxPhase::Exit,
                    held.exit.as_ref().map(|attempt| &attempt.legs),
                ),
                (
                    BoxPhase::Unwind,
                    held.unwind.as_ref().map(|attempt| &attempt.legs),
                ),
            ];
            for (phase, legs) in phases {
                let Some(legs) = legs else { continue };
                for (at, leg) in legs.iter().enumerate() {
                    let same_leg =
                        held.intent() == event.intent && phase == event.phase && at == event.leg;
                    if !same_leg && leg.broker_ref.as_deref() == Some(event.broker_ref.as_str()) {
                        return Err(Refusal::Inconsistent {
                            intent: event.intent.clone(),
                            detail: format!(
                                "broker order {} is already leg {at} of {} {}, so its fills \
                                 and postbacks would land on two legs",
                                event.broker_ref,
                                held.intent(),
                                phase.label()
                            ),
                        });
                    }
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "../../../../tests/box_arbitrage/execution/book/tracking.rs"]
mod tests;
