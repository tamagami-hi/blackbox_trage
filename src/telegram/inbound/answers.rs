use crate::telegram::html::{capitalised, escape};

pub(crate) fn done(what: &str) -> String {
    format!("✅ <b>Done</b> · {}", escape(what))
}

pub(crate) fn unchanged(what: &str) -> String {
    format!("☑️ {}", escape(&capitalised(what)))
}

pub(crate) fn refused(reason: &str) -> String {
    format!("⛔ <b>Refused</b> · {}", escape(reason))
}

#[cfg(test)]
#[path = "../../../tests/telegram/inbound/answers.rs"]
mod tests;
