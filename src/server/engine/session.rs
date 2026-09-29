use std::sync::Arc;

use tokio::sync::watch;

use crate::box_arbitrage::execution::orders::Exposure;
use crate::dhan::depth_packets::depth_url;
use crate::dhan::order_stream::Endpoint;

#[derive(Clone)]
pub(crate) struct Session {
    pub(crate) order_endpoint: Endpoint,
    pub(crate) depth_url: String,
    pub(crate) exposure: watch::Receiver<Arc<Exposure>>,
}

impl Session {
    pub(crate) fn dhan(
        client_id: &str,
        access_token: &str,
        exposure: watch::Receiver<Arc<Exposure>>,
    ) -> Self {
        Self {
            order_endpoint: Endpoint::dhan(client_id, access_token),
            depth_url: depth_url(client_id, access_token),
            exposure,
        }
    }

    pub(crate) fn opens_the_same_sockets(&self, other: &Self) -> bool {
        self.order_endpoint == other.order_endpoint
            && self.depth_url == other.depth_url
            && self.exposure.same_channel(&other.exposure)
    }
}
