use super::command::{self, Action, Parsed, Request};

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

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Standing {
    pub(crate) control: bool,
    pub(crate) master: bool,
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

pub(crate) const CONTROL_OFF: &str = "telegram control is off on the console, so only /status is \
                                      answered; it can be turned on only from the console";
pub(crate) const SPECTATOR: &str = "telegram is spectator, so this command changes nothing; send \
                                    /master 123456 with the authenticator code to take control";

pub(crate) fn decide(
    authority: Authority,
    sender: Sender,
    text: &str,
    standing: Standing,
) -> Verdict {
    if sender.chat_id != authority.chat_id {
        return Verdict::Ignore(Stranger::Chat);
    }
    if sender.user_id != Some(authority.operator_id) {
        return Verdict::Ignore(Stranger::User);
    }

    let request = match command::parse(text) {
        Parsed::NotACommand => return Verdict::Silent,
        Parsed::Unknown => return Verdict::Reply(command::help()),
        Parsed::Request(request) => request,
    };

    match request.action {
        Action::Status | Action::Help => Verdict::Act(request),
        _ if !standing.control => Verdict::Reply(CONTROL_OFF.to_owned()),
        action if action.needs_master() && !standing.master => Verdict::Reply(SPECTATOR.to_owned()),
        _ => Verdict::Act(request),
    }
}

#[cfg(test)]
#[path = "../../../tests/telegram/inbound/gate.rs"]
mod tests;
