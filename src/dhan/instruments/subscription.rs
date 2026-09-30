use super::segments::ExchangeSegment;

pub(crate) const MAX_PER_MESSAGE: usize = 100;
pub(crate) const MAX_PER_CONNECTION: usize = 5_000;
pub(crate) const MAX_CONNECTIONS: usize = 5;
pub(crate) const MAX_INSTRUMENTS: usize = MAX_PER_CONNECTION * MAX_CONNECTIONS;

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub(crate) struct Subscription {
    pub(crate) segment: ExchangeSegment,
    pub(crate) security_id: String,
}

impl Subscription {
    pub(crate) fn key(&self) -> Option<(ExchangeSegment, i32)> {
        self.security_id
            .parse::<i32>()
            .ok()
            .map(|id| (self.segment, id))
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Pool {
    pub(crate) instruments: Vec<Subscription>,
}

impl Pool {
    pub(crate) fn len(&self) -> usize {
        self.instruments.len()
    }
}
