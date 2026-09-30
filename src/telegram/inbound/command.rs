use crate::control::Switch;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Action {
    Status,
    Help,
    Master,
    Spectator,
    LiveOn,
    LiveOff,
    EngineOn,
    EngineOff,
    Kill,
    Unkill,
    Activate,
    Deactivate,
}

impl Action {
    pub(crate) const fn needs_code(self) -> bool {
        matches!(
            self,
            Self::Master | Self::LiveOn | Self::EngineOn | Self::Unkill | Self::Activate
        )
    }

    pub(crate) const fn usage(self) -> &'static str {
        match self {
            Self::Status => "/status",
            Self::Help => "/help",
            Self::Master => "/master 123456",
            Self::Spectator => "/spectator",
            Self::LiveOn => "/live on 123456",
            Self::LiveOff => "/live off",
            Self::EngineOn => "/engine on 123456",
            Self::EngineOff => "/engine off",
            Self::Kill => "/kill",
            Self::Unkill => "/unkill 123456",
            Self::Activate => "/activate live 123456",
            Self::Deactivate => "/deactivate live",
        }
    }
}

pub(crate) const ACTIONS: [Action; 12] = [
    Action::Status,
    Action::Help,
    Action::Master,
    Action::Spectator,
    Action::LiveOn,
    Action::LiveOff,
    Action::EngineOn,
    Action::EngineOff,
    Action::Kill,
    Action::Unkill,
    Action::Activate,
    Action::Deactivate,
];

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Request {
    pub(crate) action: Action,
    pub(crate) target: Option<Switch>,
    pub(crate) code: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Parsed {
    NotACommand,
    Unknown,
    Request(Request),
}

const CODE_LENGTH: usize = 6;

fn is_code(token: &str) -> bool {
    token.len() == CODE_LENGTH && token.bytes().all(|byte| byte.is_ascii_digit())
}

fn targeted(name: &str, argument: Option<&str>) -> Option<(Action, Switch)> {
    let action = match name {
        "activate" => Action::Activate,
        "deactivate" => Action::Deactivate,
        _ => return None,
    };
    Some((action, Switch::from_name(argument?)?))
}

fn action_for(name: &str, argument: Option<&str>) -> Option<Action> {
    match (name, argument) {
        ("status", None) => Some(Action::Status),
        ("help" | "start", None) => Some(Action::Help),
        ("master", None) => Some(Action::Master),
        ("spectator", None) => Some(Action::Spectator),
        ("live", Some("on")) => Some(Action::LiveOn),
        ("live", Some("off")) => Some(Action::LiveOff),
        ("engine", Some("on")) => Some(Action::EngineOn),
        ("engine", Some("off")) => Some(Action::EngineOff),
        ("kill", None) => Some(Action::Kill),
        ("unkill", None) => Some(Action::Unkill),
        _ => None,
    }
}

pub(crate) fn parse(text: &str) -> Parsed {
    let mut tokens = text.split_whitespace();
    let Some(head) = tokens.next().and_then(|head| head.strip_prefix('/')) else {
        return Parsed::NotACommand;
    };
    let name = head
        .split('@')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    let rest: Vec<String> = tokens.map(str::to_ascii_lowercase).collect();

    let (argument, code) = match rest.as_slice() {
        [] => (None, None),
        [only] if is_code(only) => (None, Some(only.clone())),
        [only] => (Some(only.as_str()), None),
        [word, code] if is_code(code) => (Some(word.as_str()), Some(code.clone())),
        _ => return Parsed::Unknown,
    };

    let (action, target) = match targeted(&name, argument) {
        Some((action, target)) => (Some(action), Some(target)),
        None => (action_for(&name, argument), None),
    };
    match action {
        Some(action) if code.is_some() && !action.needs_code() => Parsed::Unknown,
        Some(action) => Parsed::Request(Request {
            action,
            target,
            code,
        }),
        None => Parsed::Unknown,
    }
}

pub(crate) fn help() -> String {
    let lines: Vec<String> = ACTIONS
        .iter()
        .map(|action| format!("• <code>{}</code>", action.usage()))
        .collect();
    format!(
        "📖 <b>Commands</b>\n\n{}\n\n<i>123456 is the code from the enrolled authenticator; only \
         commands that add risk need one. /master and /spectator set the website: in spectator it \
         shows everything and changes nothing. /activate and /deactivate take any switch: engine, \
         autostart, login, updates, live or kill. A deactivated switch is locked on the console \
         and here, except in its safe direction.</i>",
        lines.join("\n")
    )
}

#[cfg(test)]
#[path = "../../../tests/telegram/inbound/command.rs"]
mod tests;
