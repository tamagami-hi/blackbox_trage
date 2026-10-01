use super::sockets::Socket;
use crate::server::state::EngineState;
use std::future::Future;
use std::pin::Pin;

pub(crate) trait Admits: Send + Sync {
    fn admit(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>>;
}

pub(crate) struct Budgeted {
    pub(crate) state: EngineState,
    pub(crate) socket: Socket,
}

impl Admits for Budgeted {
    fn admit(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        Box::pin(wait_for_a_slot(&self.state, self.socket))
    }
}

pub(crate) async fn wait_for_a_slot(state: &EngineState, socket: Socket) {
    state.reserve_socket_slot(socket);
}
