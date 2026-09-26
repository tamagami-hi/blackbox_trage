use super::Book;
use crate::box_arbitrage::execution::boxes::{BoxState, Refusal, exit_credit};
use crate::box_arbitrage::execution::records::Intervention;
use crate::common::money::Money;

impl Book {
    pub(super) fn intervene(&mut self, event: &Intervention) -> Result<(), Refusal> {
        let held = self.expect(&event.intent)?;
        let inconsistent = |detail: String| Refusal::Inconsistent {
            intent: event.intent.clone(),
            detail,
        };
        if event.exit_charges_units < 0 {
            return Err(inconsistent(
                "an intervention cannot carry negative exit charges".to_owned(),
            ));
        }
        let closing = match (&held.exit, held.state) {
            (Some(attempt), BoxState::Closing) => Some(attempt),
            _ => None,
        };
        let Some(attempt) = closing else {
            if event.exit_charges_units != 0 {
                return Err(inconsistent(
                    "exit charges were recorded against a box with no exit in progress".to_owned(),
                ));
            }
            held.state = BoxState::NeedsIntervention;
            held.detail = Some(event.detail.clone());
            return Ok(());
        };

        let mut offset = held.offset;
        for (at, units) in offset.iter_mut().enumerate() {
            let closed = attempt.legs[at].filled_units;
            *units = units
                .checked_add(closed)
                .filter(|total| *total <= held.legs[at].filled_units)
                .ok_or_else(|| {
                    inconsistent(format!(
                        "leg {at}'s exit closed {closed} units the entry never held"
                    ))
                })?;
        }
        let credit = exit_credit(&attempt.legs)
            .and_then(|credit| held.unwind_credit.add(credit))
            .ok_or_else(|| inconsistent("the partial exit's credit overflowed".to_owned()))?;
        let charges = held
            .unwind_charges
            .add(Money::from_units(event.exit_charges_units))
            .ok_or_else(|| inconsistent("the partial exit's charges overflowed".to_owned()))?;

        let held = self.expect(&event.intent)?;
        held.offset = offset;
        held.unwind_credit = credit;
        held.unwind_charges = charges;
        held.state = BoxState::NeedsIntervention;
        held.detail = Some(event.detail.clone());
        Ok(())
    }
}
