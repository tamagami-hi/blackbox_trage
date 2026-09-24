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
}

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

    pub(crate) fn render(&self, unix_seconds: i64) -> String {
        let second = clock::second_of_ist_day(unix_seconds);
        let mut lines = vec![format!(
            "{}{} · {:02}:{:02}:{:02} IST",
            match self.severity {
                Severity::Info => "",
                Severity::Problem => "PROBLEM · ",
            },
            self.topic.label(),
            second / 3600,
            second / 60 % 60,
            second % 60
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
        super::notify::enqueue(self.render(clock::now_seconds()));
    }
}

#[cfg(test)]
#[path = "../../tests/telegram/message.rs"]
mod tests;
