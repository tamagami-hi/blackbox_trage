use crate::common::money::{Money, format_rupees};

pub(crate) const UNFILLED: &str = "the book could not fill every leg at its limit";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum RewindReason {
    FailSafe { loss: Money, expected_net: Money },
    Unfilled,
}

impl RewindReason {
    pub(crate) fn detail(self) -> String {
        match self {
            Self::FailSafe { loss, expected_net } => format!(
                "fail-safe: unwinding the filled legs at the feed's touch would lose {}, more \
                 than its expected net of {}, so the entry is rewound at once",
                format_rupees(loss),
                format_rupees(expected_net)
            ),
            Self::Unfilled => UNFILLED.to_owned(),
        }
    }

    pub(crate) const fn fail_safe(self) -> bool {
        matches!(self, Self::FailSafe { .. })
    }
}
