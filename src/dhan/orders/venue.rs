use futures_util::future::BoxFuture;

use super::desk::{OrderDesk, Withdrawal};
use super::reads::{Found, Reader};
use super::reply::Outcome;
use super::request::{Envelope, Leg, place};
use super::updates::OrderUpdate;
use crate::box_arbitrage::execution::venue::{Placed, Venue, VenueLeg};
use crate::dhan::dhan_oauth::{DhanCredentials, cached_credentials};
use crate::dhan::instruments::segments::ExchangeSegment;
use crate::dhan::pacing::Pacer;

const NO_SESSION: &str = "no Dhan session is cached, so nothing was sent";

#[derive(Debug)]
pub(crate) struct DhanVenue {
    pacer: Pacer,
}

impl DhanVenue {
    pub(crate) const fn new(pacer: Pacer) -> Self {
        Self { pacer }
    }

    async fn place_leg(&self, leg: VenueLeg) -> Placed {
        let Some(credentials) = cached_credentials().await else {
            return not_sent(NO_SESSION.to_owned());
        };
        let desk = match OrderDesk::live(&credentials.client_id, &credentials.access_token) {
            Ok(desk) => desk,
            Err(detail) => return not_sent(detail),
        };
        let envelope = Envelope {
            segment: ExchangeSegment::NseFno,
            product: leg.product,
            order_type: leg.order_type,
            validity: leg.validity,
        };
        let wire = Leg {
            side: leg.side,
            security_id: leg.security_id,
            limit_units: leg.limit_units,
            quantity_units: leg.quantity_units,
        };
        let placement = match place(
            desk.client_id(),
            &envelope,
            leg.kind,
            &wire,
            &leg.correlation,
        ) {
            Ok(placement) => placement,
            Err(refusal) => return not_sent(refusal.describe()),
        };
        match desk.place(&placement, &self.pacer).await {
            Outcome::Accepted { order_id, .. } => Placed::Accepted {
                broker_ref: order_id,
            },
            Outcome::Rejected {
                order_id,
                code,
                detail,
            } => Placed::Rejected {
                broker_ref: order_id,
                code,
                detail,
            },
            Outcome::Unknown { detail } => Placed::Unknown(detail),
        }
    }

    async fn cancel_order(&self, broker_ref: String) -> Withdrawal {
        match session_desk().await {
            Ok(desk) => desk.cancel(&broker_ref, &self.pacer).await,
            Err(detail) => Withdrawal::Refused(detail),
        }
    }

    async fn read_order(&self, correlation: String) -> Option<OrderUpdate> {
        let credentials = cached_credentials().await?;
        let reader = Reader::live(&credentials.client_id, &credentials.access_token).ok()?;
        match reader.by_correlation(&correlation, &self.pacer).await {
            Found::Order(state) => Some(state.update()),
            Found::Absent | Found::Unknown(_) => None,
        }
    }
}

impl Venue for DhanVenue {
    fn place(&self, leg: VenueLeg) -> BoxFuture<'_, Placed> {
        Box::pin(self.place_leg(leg))
    }

    fn cancel(&self, broker_ref: String) -> BoxFuture<'_, Withdrawal> {
        Box::pin(self.cancel_order(broker_ref))
    }

    fn read(&self, correlation: String) -> BoxFuture<'_, Option<OrderUpdate>> {
        Box::pin(self.read_order(correlation))
    }
}

async fn session_desk() -> Result<OrderDesk, String> {
    let DhanCredentials {
        client_id,
        access_token,
    } = cached_credentials()
        .await
        .ok_or_else(|| NO_SESSION.to_owned())?;
    OrderDesk::live(&client_id, &access_token)
}

const fn not_sent(detail: String) -> Placed {
    Placed::Rejected {
        broker_ref: None,
        code: None,
        detail,
    }
}
