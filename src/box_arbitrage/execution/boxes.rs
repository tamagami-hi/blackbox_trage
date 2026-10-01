use super::legs::{LegFault, LegRecord};
use super::records::{BoxPhase, EntryIntent, ExitIntent, LegIntent, Settled, UnwindIntent};
use crate::box_arbitrage::strategy::box_math::{BOX_LEGS, OpenBox, net_debit};
use crate::common::money::Money;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum BoxState {
    Establishing,
    Open,
    Closing,
    Closed,
    Aborted,
    Unwinding,
    Unwound,
    NeedsIntervention,
}

impl BoxState {
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Establishing => "establishing",
            Self::Open => "open",
            Self::Closing => "closing",
            Self::Closed => "closed",
            Self::Aborted => "aborted",
            Self::Unwinding => "unwinding",
            Self::Unwound => "unwound",
            Self::NeedsIntervention => "needs_intervention",
        }
    }

    pub(crate) const fn holds_exposure(self) -> bool {
        matches!(
            self,
            Self::Establishing
                | Self::Open
                | Self::Closing
                | Self::Unwinding
                | Self::NeedsIntervention
        )
    }

    pub(crate) const fn mid_way(self) -> bool {
        matches!(
            self,
            Self::Establishing | Self::Closing | Self::Unwinding | Self::NeedsIntervention
        )
    }

    pub(crate) const fn awaits_unwind(self) -> bool {
        matches!(self, Self::NeedsIntervention)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Refusal {
    UnknownIntent(String),
    DuplicateIntent(String),
    UnknownLeg {
        intent: String,
        leg: usize,
    },
    Overfilled {
        intent: String,
        leg: usize,
        requested: u32,
        attempted: u32,
    },
    ResidualMismatch {
        intent: String,
    },
    WrongState {
        intent: String,
        state: BoxState,
        wanted: &'static str,
    },
    Inconsistent {
        intent: String,
        detail: String,
    },
}

impl Refusal {
    pub(crate) fn describe(&self) -> String {
        match self {
            Self::UnknownIntent(intent) => format!("{intent} has no entry intent on record"),
            Self::DuplicateIntent(intent) => format!("{intent} was opened twice"),
            Self::UnknownLeg { intent, leg } => format!("{intent} has no leg {leg}"),
            Self::Overfilled {
                intent,
                leg,
                requested,
                attempted,
            } => {
                format!("{intent} leg {leg} would fill {attempted} of {requested} requested units")
            }
            Self::ResidualMismatch { intent } => {
                format!("{intent} claims a residual its confirmed fills do not support")
            }
            Self::WrongState {
                intent,
                state,
                wanted,
            } => format!("{intent} is {} and not {wanted}", state.label()),
            Self::Inconsistent { intent, detail } => format!("{intent} is inconsistent: {detail}"),
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct ExitAttempt {
    pub(crate) intent: ExitIntent,
    pub(crate) legs: [LegRecord; BOX_LEGS],
}

#[derive(Clone, Debug)]
pub(crate) struct UnwindAttempt {
    pub(crate) intent: UnwindIntent,
    pub(crate) legs: [LegRecord; BOX_LEGS],
}

#[derive(Clone, Debug)]
pub(crate) struct FinishedAttempt {
    pub(crate) phase: BoxPhase,
    pub(crate) attempt: u32,
    pub(crate) legs: [LegRecord; BOX_LEGS],
}

#[derive(Clone, Debug)]
pub(crate) struct BoxRecord {
    pub(crate) entry: EntryIntent,
    pub(crate) legs: [LegRecord; BOX_LEGS],
    pub(crate) exit: Option<ExitAttempt>,
    pub(crate) unwind: Option<UnwindAttempt>,
    pub(crate) finished: Vec<FinishedAttempt>,
    pub(crate) unwind_attempts: u32,
    pub(crate) entry_round: u32,
    pub(crate) unwind_credit: Money,
    pub(crate) unwind_charges: Money,
    pub(crate) offset: [u32; BOX_LEGS],
    pub(crate) charges_incurred: Money,
    pub(crate) state: BoxState,
    pub(crate) position: Option<OpenBox>,
    pub(crate) reserved: Money,
    pub(crate) settled: Option<Settled>,
    pub(crate) realised: Option<(i64, Money)>,
    pub(crate) detail: Option<String>,
    pub(crate) opened_at_ms: i64,
    pub(crate) resolved_at_ms: Option<i64>,
}

impl BoxRecord {
    pub(super) fn opened(at_ms: i64, entry: &EntryIntent) -> Self {
        Self {
            entry: entry.clone(),
            legs: entry.legs.map(LegRecord::planned),
            exit: None,
            unwind: None,
            finished: Vec::new(),
            unwind_attempts: 0,
            entry_round: 0,
            unwind_credit: Money::ZERO,
            unwind_charges: Money::ZERO,
            offset: [0; BOX_LEGS],
            charges_incurred: Money::ZERO,
            state: BoxState::Establishing,
            position: None,
            reserved: Money::ZERO,
            settled: None,
            realised: None,
            detail: None,
            opened_at_ms: at_ms,
            resolved_at_ms: None,
        }
    }

    pub(crate) fn intent(&self) -> &str {
        &self.entry.intent
    }

    pub(crate) fn holds_margin(&self) -> bool {
        self.reserved > Money::ZERO && self.state.holds_exposure()
    }

    pub(super) fn phase_legs(&mut self, phase: BoxPhase) -> Option<&mut [LegRecord; BOX_LEGS]> {
        match phase {
            BoxPhase::Entry => Some(&mut self.legs),
            BoxPhase::Exit => self.exit.as_mut().map(|attempt| &mut attempt.legs),
            BoxPhase::Unwind => self.unwind.as_mut().map(|attempt| &mut attempt.legs),
        }
    }

    pub(crate) fn working_legs(&self) -> usize {
        let exit = self.exit.as_ref().map(|attempt| &attempt.legs);
        let unwind = self.unwind.as_ref().map(|attempt| &attempt.legs);
        [Some(&self.legs), exit, unwind]
            .into_iter()
            .flatten()
            .flat_map(|legs| legs.iter())
            .filter(|leg| leg.working())
            .count()
    }

    pub(crate) fn residual_units(&self) -> [u32; BOX_LEGS] {
        std::array::from_fn(|at| self.legs[at].filled_units.saturating_sub(self.offset[at]))
    }

    pub(super) fn all_filled(legs: &[LegRecord; BOX_LEGS]) -> bool {
        legs.iter().all(LegRecord::is_filled)
    }
}

pub(super) fn filled_debit(legs: &[LegRecord; BOX_LEGS]) -> Option<Money> {
    net_debit(legs.iter().map(|leg| (leg.intent.side, leg.turnover)))
}

pub(super) fn exit_credit(legs: &[LegRecord; BOX_LEGS]) -> Option<Money> {
    net_debit(legs.iter().map(|leg| (leg.intent.side, leg.turnover)))?.negated()
}

pub(super) fn check_legs(
    intent: &str,
    legs: &[LegIntent; BOX_LEGS],
    quantity_units: u32,
) -> Result<(), Refusal> {
    for (at, leg) in legs.iter().enumerate() {
        if leg.quantity_units != quantity_units {
            return Err(Refusal::Inconsistent {
                intent: intent.to_owned(),
                detail: format!(
                    "leg {at} asks for {} units against a box of {quantity_units}",
                    leg.quantity_units
                ),
            });
        }
        if leg.limit_units <= 0 {
            return Err(Refusal::Inconsistent {
                intent: intent.to_owned(),
                detail: format!("leg {at} carries no usable limit price"),
            });
        }
    }
    Ok(())
}

pub(super) fn fault_of(intent: &str, leg: usize, fault: LegFault) -> Refusal {
    match fault {
        LegFault::Overfilled {
            requested,
            attempted,
        } => Refusal::Overfilled {
            intent: intent.to_owned(),
            leg,
            requested,
            attempted,
        },
        LegFault::Contradiction(detail) => Refusal::Inconsistent {
            intent: intent.to_owned(),
            detail: format!("leg {leg}: {detail}"),
        },
        LegFault::Overflow => Refusal::Inconsistent {
            intent: intent.to_owned(),
            detail: format!("leg {leg} overflowed"),
        },
    }
}
