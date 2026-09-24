use super::super::boxes::Refusal;
use super::super::records::{Acknowledged, BoxPhase, Dispatched, correlation};
use super::Book;

impl Book {
    fn attempt_of(&self, intent: &str, phase: BoxPhase) -> Result<u32, Refusal> {
        let held = self
            .boxes
            .get(intent)
            .ok_or_else(|| Refusal::UnknownIntent(intent.to_owned()))?;
        let attempt = match phase {
            BoxPhase::Entry => Some(0),
            BoxPhase::Exit => held.exit.as_ref().map(|attempt| attempt.intent.attempt),
            BoxPhase::Unwind => held.unwind.as_ref().map(|attempt| attempt.intent.attempt),
        };
        attempt.ok_or(Refusal::WrongState {
            intent: intent.to_owned(),
            state: held.state,
            wanted: phase.label(),
        })
    }

    pub(super) fn check_dispatch(&self, event: &Dispatched) -> Result<(), Refusal> {
        let attempt = self.attempt_of(&event.intent, event.phase)?;
        let expected = correlation(&event.intent, event.phase, attempt, event.leg);
        if event.correlation == expected {
            return Ok(());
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
#[path = "../../../tests/execution/book/tracking.rs"]
mod tests;
