use super::command::{self, Parsed, Request};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Authority {
    pub(crate) chat_id: i64,
    pub(crate) operator_id: i64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Sender {
    pub(crate) chat_id: i64,
    pub(crate) user_id: Option<i64>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Verdict {
    Ignore(Stranger),
    Silent,
    Reply(String),
    Act(Request),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Stranger {
    Chat,
    User,
}

pub(crate) fn decide(authority: Authority, sender: Sender, text: &str) -> Verdict {
    if sender.chat_id != authority.chat_id {
        return Verdict::Ignore(Stranger::Chat);
    }
    if sender.user_id != Some(authority.operator_id) {
        return Verdict::Ignore(Stranger::User);
    }
    match command::parse(text) {
        Parsed::NotACommand => Verdict::Silent,
        Parsed::Unknown => Verdict::Reply(command::help()),
        Parsed::Request(request) => Verdict::Act(request),
    }
}

#[cfg(test)]
#[path = "../../../tests/telegram/inbound/gate.rs"]
mod tests;
