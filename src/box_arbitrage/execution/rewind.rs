use crate::common::money::{Money, format_rupees};

pub(crate) const UNFILLED: &str = "the book could not fill every leg at its limit";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum PricedOn {
    Quote,
}

impl PricedOn {
    const fn label(self) -> &'static str {
        match self {
            Self::Quote => "at Dhan's quote",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum RewindReason {
    FailSafe {
        loss: Money,
        expected_net: Money,
        on: PricedOn,
    },
    Disappeared {
        net: Money,
        on: PricedOn,
    },
    Unpriced(PricedOn),
    RewindShare {
        net: Money,
    },
    Unquoted,
    RetryUnpriced,
    OrderBudget,
    WoundDown,
    Refused,
    OrderWindow,
    Unfilled,
}

impl RewindReason {
    pub(crate) fn detail(self) -> String {
        match self {
            Self::FailSafe {
                loss,
                expected_net,
                on,
            } => format!(
                "fail-safe: unwinding the filled legs {} would lose {}, more than its expected \
                 net of {}, so the entry is rewound at once",
                on.label(),
                format_rupees(loss),
                format_rupees(expected_net)
            ),
            Self::Disappeared { net, on } => format!(
                "box disappeared: {}, finishing it nets {}, under the entry gate or the retry \
                 share of its expected net",
                on.label(),
                format_rupees(net)
            ),
            Self::Unpriced(on) => format!(
                "box disappeared: {}, a leg it still needs cannot be priced for its remaining \
                 units",
                on.label()
            ),
            Self::RewindShare { net } => format!(
                "rewind share: with a leg still working, finishing the box at the touch nets {}, \
                 at or under the rewind share of its expected net",
                format_rupees(net)
            ),
            Self::Unquoted => {
                "Dhan's quote could not be read for its retry, so it is rewound rather than \
                 retried blind"
                    .to_owned()
            }
            Self::RetryUnpriced => "its retry could not be priced into orders".to_owned(),
            Self::OrderBudget => "the day's order budget cannot cover its retry".to_owned(),
            Self::WoundDown => "the engine is draining or past the entry's close-by, so a \
                                partial entry is rewound rather than retried"
                .to_owned(),
            Self::Refused => {
                "refused: a leg ended in a refusal, which a retry cannot mend".to_owned()
            }
            Self::OrderWindow => "order window: another try would leave Dhan's minute or hour \
                                  order window too small to close every box already held, so the \
                                  entry is rewound"
                .to_owned(),
            Self::Unfilled => UNFILLED.to_owned(),
        }
    }

    pub(crate) const fn fail_safe(self) -> bool {
        matches!(self, Self::FailSafe { .. })
    }
}
