use std::sync::Arc;

use futures_util::future::BoxFuture;

use super::records::Mode;
use crate::control::profiles::{OrderType, ProductKind, Validity};
use crate::dhan_api::orders::desk::Withdrawal;
use crate::dhan_api::orders::request::Kind;
use crate::dhan_api::orders::updates::OrderUpdate;
use crate::strategy::depth::Side;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct VenueLeg {
    pub(crate) correlation: String,
    pub(crate) kind: Kind,
    pub(crate) side: Side,
    pub(crate) security_id: i32,
    pub(crate) limit_units: i64,
    pub(crate) quantity_units: u32,
    pub(crate) order_type: OrderType,
    pub(crate) validity: Validity,
    pub(crate) product: ProductKind,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Placed {
    Accepted {
        broker_ref: String,
    },
    Rejected {
        broker_ref: Option<String>,
        code: Option<String>,
        detail: String,
    },
    Unknown(String),
}

pub(crate) trait Venue: Send + Sync + std::fmt::Debug {
    fn place(&self, leg: VenueLeg) -> BoxFuture<'_, Placed>;
    fn cancel(&self, broker_ref: String) -> BoxFuture<'_, Withdrawal>;
    fn read(&self, correlation: String) -> BoxFuture<'_, Option<OrderUpdate>>;
}

#[derive(Clone, Debug)]
pub(crate) enum Placer {
    Paper,
    Live(Arc<dyn Venue>),
}

impl Placer {
    pub(crate) const fn mode(&self) -> Mode {
        match self {
            Self::Paper => Mode::Paper,
            Self::Live(_) => Mode::Live,
        }
    }
}
