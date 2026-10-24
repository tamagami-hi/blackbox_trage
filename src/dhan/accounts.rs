use tokio::time::Duration;

use super::dhan_oauth::{DhanCredentials, cached_credentials};
use super::pacing::{Bucket, Pacer, Priority};
use crate::metrics::limits::{QUOTE_GUARD_MILLIS, QUOTES_PER_SECOND};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Lane {
    Quote,
    MarginEstimate,
}

pub(crate) struct Turn {
    pub(crate) credentials: DhanCredentials,
    pub(crate) bucket: Bucket,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Missed {
    NoSession,
    NoPermit,
}

impl Lane {
    pub(crate) const fn bucket(self) -> Bucket {
        match self {
            Self::Quote => Bucket::Quote,
            Self::MarginEstimate => Bucket::NonTrading,
        }
    }
}

pub(crate) async fn take_turn(
    pacer: &Pacer,
    lane: Lane,
    priority: Priority,
    within: Duration,
) -> Result<Turn, Missed> {
    if cached_credentials().await.is_none() {
        return Err(Missed::NoSession);
    }
    let bucket = lane.bucket();
    if !pacer.permit_within(bucket, priority, within).await {
        return Err(Missed::NoPermit);
    }
    let credentials = cached_credentials().await.ok_or(Missed::NoSession)?;
    Ok(Turn {
        credentials,
        bucket,
    })
}

pub(crate) const fn poll_every() -> Duration {
    Duration::from_millis(1_000 / QUOTES_PER_SECOND + QUOTE_GUARD_MILLIS)
}

#[cfg(test)]
#[path = "../../tests/dhan/accounts.rs"]
mod tests;
