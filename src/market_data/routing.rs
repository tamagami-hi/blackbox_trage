use crate::dhan_api::instruments::master::OptionType;
use crate::dhan_api::instruments::segments::ExchangeSegment;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(super) struct Route {
    pub(super) segment: ExchangeSegment,
    pub(super) security_id: i32,
}

#[derive(Clone, Copy, Debug)]
pub(super) enum Location {
    Spot {
        underlying: usize,
    },
    Contract {
        underlying: usize,
        strike: usize,
        option_type: OptionType,
        flat: usize,
    },
    Retained {
        at: usize,
    },
}

pub(super) use crate::dhan_api::instruments::master::security_id_of as wire_id;
