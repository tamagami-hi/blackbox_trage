use crate::dhan_api::orders::reply::Status;

pub(crate) const COULD_NOT_FILL: &[&str] = &[];

const RATE_LIMITED: &str = "DH-904";
const REWIND_CODES: [&str; 6] = ["DH-901", "DH-902", "DH-903", "DH-905", "DH-906", "DH-907"];
const READ_FIRST_CODES: [&str; 2] = ["DH-908", "DH-909"];

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Ending {
    Placement {
        code: Option<String>,
    },
    Status {
        status: Status,
        code: Option<String>,
        reason: Option<String>,
        requested: bool,
    },
    PaperShort,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Class {
    Retry,
    Rewind,
    ReadFirst,
}

pub(crate) fn classify(ending: &Ending) -> Class {
    match ending {
        Ending::PaperShort => Class::Retry,
        Ending::Placement { code } => placement(code.as_deref()),
        Ending::Status {
            status,
            code,
            reason,
            requested,
        } => match status {
            Status::Expired => Class::Retry,
            Status::Cancelled if !requested => Class::Retry,
            Status::Rejected if listed(code.as_deref()) || listed(reason.as_deref()) => {
                Class::Retry
            }
            Status::Transit => Class::ReadFirst,
            Status::Cancelled
            | Status::Rejected
            | Status::Pending
            | Status::PartTraded
            | Status::Traded => Class::Rewind,
        },
    }
}

fn placement(code: Option<&str>) -> Class {
    match code {
        Some(RATE_LIMITED) => Class::Retry,
        Some(code) if READ_FIRST_CODES.contains(&code) => Class::ReadFirst,
        Some(code) if REWIND_CODES.contains(&code) => Class::Rewind,
        Some(_) | None => Class::Rewind,
    }
}

fn listed(text: Option<&str>) -> bool {
    text.is_some_and(|found| COULD_NOT_FILL.iter().any(|listed| found.contains(listed)))
}

#[cfg(test)]
#[path = "../../tests/execution/retry.rs"]
mod tests;
