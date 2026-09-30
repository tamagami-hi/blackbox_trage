use super::{EngineState, now_millis};
use crate::collector::charges::ChargeCheck;

impl EngineState {
    pub(crate) fn publish_charges(&self, check: ChargeCheck) {
        self.update(move |snapshot, _| snapshot.charges = Some(check.clone()));
    }

    pub(crate) fn charges_failed(&self, day: &str, detail: String) {
        let day = day.to_owned();
        self.update(move |snapshot, _| {
            let kept = snapshot
                .charges
                .clone()
                .filter(|check| check.day == day)
                .unwrap_or_else(|| ChargeCheck {
                    day: day.clone(),
                    ..ChargeCheck::default()
                });
            snapshot.charges = Some(ChargeCheck {
                checked_at_ms: now_millis(),
                failure: Some(detail.clone()),
                ..kept
            });
        });
    }
}
