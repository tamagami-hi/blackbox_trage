use std::sync::atomic::{AtomicU64, Ordering};

use tokio::time::Duration;

use super::dhan_oauth::{Account, DhanCredentials, cached_credentials, helper};
use super::pacing::Bucket;
use crate::metrics::limits::{QUOTE_GUARD_MILLIS, QUOTES_PER_SECOND};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Lane {
    Quote,
    MarginEstimate,
}

pub(crate) struct Turn {
    pub(crate) account: Account,
    pub(crate) credentials: DhanCredentials,
    pub(crate) bucket: Bucket,
}

static TURNS: [AtomicU64; 2] = [AtomicU64::new(0), AtomicU64::new(0)];

impl Lane {
    const fn at(self) -> usize {
        match self {
            Self::Quote => 0,
            Self::MarginEstimate => 1,
        }
    }

    pub(crate) const fn bucket(self, account: Account) -> Bucket {
        match (self, account) {
            (Self::Quote, Account::Trading) => Bucket::Quote,
            (Self::Quote, Account::Helper) => Bucket::HelperQuote,
            (Self::MarginEstimate, Account::Trading) => Bucket::NonTrading,
            (Self::MarginEstimate, Account::Helper) => Bucket::HelperNonTrading,
        }
    }
}

pub(crate) fn account_for(turn: u64, helper_ready: bool) -> Account {
    if helper_ready && turn % 2 == 1 {
        Account::Helper
    } else {
        Account::Trading
    }
}

pub(crate) async fn next_turn(lane: Lane) -> Option<Turn> {
    let helper = helper::credentials();
    let turn = TURNS[lane.at()].fetch_add(1, Ordering::Relaxed);
    let account = account_for(turn, helper.is_some());
    let credentials = match (account, helper) {
        (Account::Helper, Some(credentials)) => credentials,
        _ => cached_credentials().await?,
    };
    Some(Turn {
        account,
        credentials,
        bucket: lane.bucket(account),
    })
}

pub(crate) fn count() -> u32 {
    if helper::credentials().is_some() {
        2
    } else {
        1
    }
}

pub(crate) fn poll_every() -> Duration {
    Duration::from_millis(1_000 / QUOTES_PER_SECOND + QUOTE_GUARD_MILLIS) / count()
}

#[cfg(test)]
#[path = "../../tests/dhan/accounts.rs"]
mod tests;
