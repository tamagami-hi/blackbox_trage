use super::Book;
use crate::box_arbitrage::execution::boxes::{ExitAttempt, UnwindAttempt};
use crate::box_arbitrage::execution::legs::LegRecord;

impl Book {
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
                    && one.entry_round == two.entry_round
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
}

fn same_leg((one, two): (&LegRecord, &LegRecord)) -> bool {
    one.filled_units == two.filled_units
        && one.retries == two.retries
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
