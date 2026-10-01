use tokio::time::Duration;

use super::dhan_oauth::{Account, DhanCredentials, cached_credentials, helper};
use super::pacing::{Bucket, Choice, Pacer, Priority};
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

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Missed {
    NoSession,
    NoPermit,
}

impl Lane {
    pub(crate) const fn bucket(self, account: Account) -> Bucket {
        match (self, account) {
            (Self::Quote, Account::Trading) => Bucket::Quote,
            (Self::Quote, Account::Helper) => Bucket::HelperQuote,
            (Self::MarginEstimate, Account::Trading) => Bucket::NonTrading,
            (Self::MarginEstimate, Account::Helper) => Bucket::HelperNonTrading,
        }
    }

    pub(crate) const fn choice(self, trading: bool, helper: bool) -> Option<Choice> {
        match (trading, helper) {
            (true, true) => Some(Choice::either(
                self.bucket(Account::Trading),
                self.bucket(Account::Helper),
            )),
            (true, false) => Some(Choice::of(self.bucket(Account::Trading))),
            (false, true) => Some(Choice::of(self.bucket(Account::Helper))),
            (false, false) => None,
        }
    }
}

pub(crate) const fn account_of(bucket: Bucket) -> Account {
    match bucket {
        Bucket::HelperQuote | Bucket::HelperNonTrading => Account::Helper,
        Bucket::Order | Bucket::Data | Bucket::Quote | Bucket::NonTrading => Account::Trading,
    }
}

pub(crate) async fn take_turn(
    pacer: &Pacer,
    lane: Lane,
    priority: Priority,
    within: Duration,
) -> Result<Turn, Missed> {
    let trading = cached_credentials().await.is_some();
    let choice = lane
        .choice(trading, helper::credentials().is_some())
        .ok_or(Missed::NoSession)?;
    let bucket = pacer
        .permit_any_within(choice, priority, within)
        .await
        .ok_or(Missed::NoPermit)?;
    let account = account_of(bucket);
    let credentials = match account {
        Account::Helper => helper::credentials(),
        Account::Trading => cached_credentials().await,
    }
    .ok_or(Missed::NoSession)?;
    Ok(Turn {
        account,
        credentials,
        bucket,
    })
}

pub(crate) fn denied(account: Account, detail: &str) {
    if account == Account::Helper {
        helper::refused(detail);
    }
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
