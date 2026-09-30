use std::future::Future;
use std::pin::Pin;
use std::time::Duration;

use super::sockets::{Admission, CLOSE_WAIT_MILLIS, Socket};
use crate::server::state::{EngineState, GivingWay};

const POLL: Duration = Duration::from_millis(50);

pub(crate) trait Admits: Send + Sync {
    fn admit(&self) -> Pin<Box<dyn Future<Output = GivingWay> + Send + '_>>;
}

pub(crate) struct Budgeted {
    pub(crate) state: EngineState,
    pub(crate) socket: Socket,
}

impl Admits for Budgeted {
    fn admit(&self) -> Pin<Box<dyn Future<Output = GivingWay> + Send + '_>> {
        Box::pin(wait_for_a_slot(&self.state, self.socket))
    }
}

pub(crate) async fn wait_for_a_slot(state: &EngineState, socket: Socket) -> GivingWay {
    let mut giving_way = state.gives_way_for(socket);
    loop {
        match state.reserve_socket_slot(socket) {
            Admission::Open => return giving_way,
            Admission::Wait { until_ms } => {
                state.socket_waited(socket, until_ms);
                let left = until_ms.saturating_sub(state.socket_clock_ms());
                if left > 0 {
                    tokio::time::sleep(Duration::from_millis(left as u64)).await;
                }
            }
            Admission::CloseDepthFirst { slot } => {
                giving_way.also(slot);
                if !closed_within(state, socket, slot).await {
                    state.socket_close_unconfirmed(slot);
                }
            }
        }
    }
}

async fn closed_within(state: &EngineState, socket: Socket, slot: usize) -> bool {
    let confirmed = async {
        loop {
            if state.reserve_socket_slot(socket) == Admission::Open
                || state
                    .socket_standing(Socket::Depth(slot))
                    .counts_at(state.socket_clock_ms())
                    == 0
            {
                return;
            }
            tokio::time::sleep(POLL).await;
        }
    };
    tokio::time::timeout(Duration::from_millis(CLOSE_WAIT_MILLIS as u64), confirmed)
        .await
        .is_ok()
}

#[cfg(test)]
#[path = "../../tests/dhan/socket_admission.rs"]
mod tests;
