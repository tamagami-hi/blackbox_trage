use super::html::{capitalised, escape};
use crate::market::clock;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Severity {
    Info,
    Problem,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Topic {
    Engine,
    Control,
    Login,
    Universe,
    Feed,
    Execution,
    Trade,
    Margin,
    Collector,
    Session,
}

impl Topic {
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Engine => "engine",
            Self::Control => "control",
            Self::Login => "login",
            Self::Universe => "universe",
            Self::Feed => "feed",
            Self::Execution => "execution",
            Self::Trade => "trade",
            Self::Margin => "margin",
            Self::Collector => "collector",
            Self::Session => "session",
        }
    }

    pub(crate) const fn icon(self) -> &'static str {
        match self {
            Self::Engine => "🖥",
            Self::Control => "🎛",
            Self::Login => "🔑",
            Self::Universe => "🌐",
            Self::Feed => "📡",
            Self::Execution => "⚙️",
            Self::Trade => "💹",
            Self::Margin => "🏦",
            Self::Collector => "🗄",
            Self::Session => "🕒",
        }
    }
}

const PROBLEM_ICON: &str = "🚨";
const ERROR_ICON: &str = "⚠️";
const NEXT_ICON: &str = "➡️";

#[derive(Clone, Debug)]
pub(crate) struct Notice {
    severity: Severity,
    topic: Topic,
    headline: String,
    facts: Vec<(&'static str, String)>,
    error: Option<String>,
    next: Option<String>,
}

impl Notice {
    pub(crate) fn info(topic: Topic, headline: impl Into<String>) -> Self {
        Self::of(Severity::Info, topic, headline.into())
    }

    pub(crate) fn problem(topic: Topic, headline: impl Into<String>) -> Self {
        Self::of(Severity::Problem, topic, headline.into())
    }

    const fn of(severity: Severity, topic: Topic, headline: String) -> Self {
        Self {
            severity,
            topic,
            headline,
            facts: Vec::new(),
            error: None,
            next: None,
        }
    }

    pub(crate) fn fact(mut self, label: &'static str, value: impl ToString) -> Self {
        self.facts.push((label, value.to_string()));
        self
    }

    pub(crate) fn error(mut self, detail: impl Into<String>) -> Self {
        self.error = Some(detail.into());
        self
    }

    pub(crate) fn next(mut self, step: impl Into<String>) -> Self {
        self.next = Some(step.into());
        self
    }

    pub(crate) fn html(&self, unix_seconds: i64) -> String {
        let (icon, title) = match self.severity {
            Severity::Info => (self.topic.icon(), self.topic.label().to_uppercase()),
            Severity::Problem => (
                PROBLEM_ICON,
                format!("{} · PROBLEM", self.topic.label().to_uppercase()),
            ),
        };
        let mut lines = vec![
            format!("{icon} <b>{title}</b> · <i>{} IST</i>", ist(unix_seconds)),
            format!("<b>{}</b>", escape(&capitalised(&self.headline))),
        ];
        if !self.facts.is_empty() {
            lines.push(String::new());
            lines.extend(self.facts.iter().map(|(label, value)| {
                format!(
                    "• {}: <b>{}</b>",
                    escape(&capitalised(label)),
                    escape(value)
                )
            }));
        }
        if let Some(error) = &self.error {
            lines.push(String::new());
            lines.push(format!("{ERROR_ICON} <b>Error</b>"));
            lines.push(format!(
                "<blockquote expandable>{}</blockquote>",
                escape(error)
            ));
        }
        if let Some(next) = &self.next {
            lines.push(String::new());
            lines.push(format!("{NEXT_ICON} <i>{}</i>", escape(&capitalised(next))));
        }
        lines.join("\n")
    }

    pub(crate) fn render(&self, unix_seconds: i64) -> String {
        let mut lines = vec![format!(
            "{}{} · {} IST",
            match self.severity {
                Severity::Info => "",
                Severity::Problem => "PROBLEM · ",
            },
            self.topic.label(),
            ist(unix_seconds)
        )];
        lines.push(self.headline.clone());
        lines.extend(
            self.facts
                .iter()
                .map(|(label, value)| format!("{label}: {value}")),
        );
        if let Some(error) = &self.error {
            lines.push(format!("error: {error}"));
        }
        if let Some(next) = &self.next {
            lines.push(format!("next: {next}"));
        }
        lines.join("\n")
    }

    pub(crate) fn send(self) {
        super::notify::enqueue(self.html(clock::now_seconds()));
    }
}

fn ist(unix_seconds: i64) -> String {
    let second = clock::second_of_ist_day(unix_seconds);
    format!(
        "{:02}:{:02}:{:02}",
        second / 3600,
        second / 60 % 60,
        second % 60
    )
}

#[cfg(test)]
#[path = "../../tests/telegram/message.rs"]
mod tests;
