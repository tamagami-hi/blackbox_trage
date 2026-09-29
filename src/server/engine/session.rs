use std::sync::Arc;
use std::time::Duration;

use tokio::sync::watch;

use crate::box_arbitrage::execution::orders::Exposure;
use crate::dhan::depth_packets::depth_url;
use crate::dhan::order_stream::Endpoint;

#[derive(Clone)]
pub(crate) struct Session {
    pub(crate) order_endpoint: Endpoint,
    pub(crate) depth_url: String,
    pub(crate) order_stream_tail: Duration,
    pub(crate) exposure: watch::Receiver<Arc<Exposure>>,
}

impl Session {
    pub(crate) fn dhan(
        client_id: &str,
        access_token: &str,
        order_stream_tail: Duration,
        exposure: watch::Receiver<Arc<Exposure>>,
    ) -> Self {
        Self {
            order_endpoint: Endpoint::dhan(client_id, access_token),
            depth_url: depth_url(client_id, access_token),
            order_stream_tail,
            exposure,
        }
    }

    pub(crate) fn opens_the_same_sockets(&self, other: &Self) -> bool {
        self.order_endpoint == other.order_endpoint
            && self.depth_url == other.depth_url
            && self.exposure.same_channel(&other.exposure)
    }

    pub(crate) fn serves_the_same(&self, other: &Self) -> bool {
        self.opens_the_same_sockets(other) && self.order_stream_tail == other.order_stream_tail
    }
}
