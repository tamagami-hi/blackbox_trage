use std::sync::atomic::{AtomicBool, Ordering};

use super::channel::Channel;

static OUTBOUND_ENABLED: AtomicBool = AtomicBool::new(false);

pub(crate) fn set_outbound_enabled(enabled: bool) {
    OUTBOUND_ENABLED.store(enabled, Ordering::Relaxed);
}

pub(crate) fn outbound_enabled() -> bool {
    OUTBOUND_ENABLED.load(Ordering::Relaxed)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Severity {
    Info,
    Problem,
}

impl Severity {
    pub(super) const fn prefix(self) -> &'static str {
        match self {
            Self::Info => "",
            Self::Problem => "PROBLEM ",
        }
    }
}

pub(crate) fn notify(severity: Severity, text: impl Into<String>) {
    if !outbound_enabled() {
        return;
    }
    let Some(channel) = Channel::from_env() else {
        return;
    };
    let body = format!("{}{}", severity.prefix(), text.into());
    tokio::spawn(async move {
        if let Err(error) = channel.send(&body).await {
            eprintln!("Telegram notification failed: {error:#}");
        }
    });
}

#[cfg(test)]
#[path = "../../tests/telegram/notify.rs"]
mod tests;
