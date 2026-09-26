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

#[derive(Clone, Debug)]
pub(crate) struct Pool {
    pub(crate) label: &'static str,
    pub(crate) instruments: Vec<Subscription>,
}

impl Pool {
    pub(crate) fn len(&self) -> usize {
        self.instruments.len()
    }

    pub(crate) fn messages(&self) -> std::slice::Chunks<'_, Subscription> {
        self.instruments.chunks(MAX_PER_MESSAGE)
    }

    pub(crate) fn message_count(&self) -> usize {
        self.instruments.len().div_ceil(MAX_PER_MESSAGE)
    }

    pub(crate) fn connections_required(&self) -> usize {
        self.instruments.len().div_ceil(MAX_PER_CONNECTION)
    }
}
