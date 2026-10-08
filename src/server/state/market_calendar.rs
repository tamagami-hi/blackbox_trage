use std::sync::{Arc, PoisonError};

use serde::Serialize;

use super::EngineState;
use crate::market::calendar::{self, Holidays, Special};

#[derive(Clone, Debug, Serialize)]
pub(crate) struct SessionRow {
    pub(crate) day: String,
    pub(crate) opens_minute: i64,
    pub(crate) closes_minute: i64,
}

#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct CalendarView {
    pub(crate) holidays: Vec<String>,
    pub(crate) sessions: Vec<SessionRow>,
    pub(crate) file_holidays: usize,
}

impl CalendarView {
    pub(crate) fn of(special: &Special, file_holidays: usize) -> Self {
        Self {
            holidays: special.holidays.iter().cloned().collect(),
            sessions: special
                .sessions
                .iter()
                .map(|(day, session)| SessionRow {
                    day: day.clone(),
                    opens_minute: session.opens_minute,
                    closes_minute: session.closes_minute,
                })
                .collect(),
            file_holidays,
        }
    }
}

pub(crate) fn loaded() -> (Arc<Holidays>, Special) {
    let file = calendar::load(&calendar::path());
    let special = calendar::load_special(&calendar::special_path());
    calendar::install(Arc::new(file.with_special(&special)));
    (Arc::new(file), special)
}

impl EngineState {
    pub(crate) fn change_calendar(
        &self,
        change: impl FnOnce(&Special) -> Result<Special, String>,
    ) -> Result<(), String> {
        let mut held = self.special.lock().unwrap_or_else(PoisonError::into_inner);
        let next = change(&held)?;
        calendar::save_special(&calendar::special_path(), &next)
            .map_err(|error| format!("the calendar could not be saved: {error}"))?;
        calendar::install(Arc::new(self.file_holidays.with_special(&next)));
        let view = CalendarView::of(&next, self.file_holidays.len());
        *held = next;
        drop(held);
        self.update(move |snapshot, _| snapshot.calendar = view);
        self.publish_authority();
        self.calendar_signal.notify_waiters();
        Ok(())
    }

    pub(crate) async fn wait_for_calendar_change(&self) {
        self.calendar_signal.notified().await;
    }

    #[cfg(test)]
    pub(crate) fn calendar_changed_in_memory(&self) {
        self.calendar_signal.notify_waiters();
    }
}
