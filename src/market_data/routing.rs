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
}

pub(super) fn wire_id(security_id: &str) -> Option<i32> {
    let parsed = security_id.parse::<i32>().ok()?;
    (parsed > 0 && parsed.to_string() == security_id).then_some(parsed)
}
