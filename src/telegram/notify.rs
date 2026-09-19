use super::channel::Channel;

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
