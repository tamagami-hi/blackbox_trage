use std::collections::VecDeque;

use crate::otp::{code_for_step, step_of};

pub(crate) const FAILURE_LIMIT: usize = 5;
pub(crate) const FAILURE_WINDOW_SECONDS: u64 = 600;
pub(crate) const LOCKOUT_SECONDS: u64 = 600;
const DRIFT_STEPS: u64 = 1;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Refusal {
    Missing,
    Locked { until: u64 },
    Wrong { locked_until: Option<u64> },
    Reused,
}

impl Refusal {
    pub(crate) fn reason(&self, now: u64) -> String {
        match self {
            Self::Missing => {
                "this command adds risk, so it needs the 6-digit code from the enrolled \
                 authenticator"
                    .to_owned()
            }
            Self::Locked { until } => format!(
                "commands that need a code are locked for another {}s after {FAILURE_LIMIT} \
                 wrong codes",
                until.saturating_sub(now)
            ),
            Self::Wrong { locked_until: None } => "that code is not valid now".to_owned(),
            Self::Wrong {
                locked_until: Some(until),
            } => format!(
                "that code is not valid now, and it was the {FAILURE_LIMIT}th wrong code in \
                 {}m: commands that need a code are locked for {}s",
                FAILURE_WINDOW_SECONDS / 60,
                until.saturating_sub(now)
            ),
            Self::Reused => {
                "that code was already used; wait for the next one from the authenticator"
                    .to_owned()
            }
        }
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct CodeGuard {
    failures: VecDeque<u64>,
    locked_until: Option<u64>,
}

impl CodeGuard {
    pub(crate) fn check(
        &mut self,
        secret: &[u8],
        code: Option<&str>,
        last_accepted_step: Option<u64>,
        now: u64,
    ) -> Result<u64, Refusal> {
        if let Some(until) = self.locked_until.filter(|until| *until > now) {
            return Err(Refusal::Locked { until });
        }
        self.locked_until = None;
        let Some(code) = code else {
            return Err(Refusal::Missing);
        };

        let current = step_of(now);
        let matched = (current.saturating_sub(DRIFT_STEPS)..=current + DRIFT_STEPS)
            .find(|step| code_for_step(secret, *step) == code);

        match matched {
            Some(step) if last_accepted_step.is_some_and(|last| step <= last) => {
                Err(Refusal::Reused)
            }
            Some(step) => {
                self.failures.clear();
                Ok(step)
            }
            None => Err(self.fail(now)),
        }
    }

    fn fail(&mut self, now: u64) -> Refusal {
        while self
            .failures
            .front()
            .is_some_and(|at| now.saturating_sub(*at) >= FAILURE_WINDOW_SECONDS)
        {
            self.failures.pop_front();
        }
        self.failures.push_back(now);
        if self.failures.len() < FAILURE_LIMIT {
            return Refusal::Wrong { locked_until: None };
        }
        self.failures.clear();
        let until = now + LOCKOUT_SECONDS;
        self.locked_until = Some(until);
        Refusal::Wrong {
            locked_until: Some(until),
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/telegram/inbound/code.rs"]
mod tests;
