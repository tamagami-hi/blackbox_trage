use std::sync::Arc;

use tokio::sync::watch;

use crate::box_arbitrage::execution::orders::Exposure;
use crate::control::Switch;
use crate::server::state::EngineState;

pub(super) fn holds_live(exposure: &Exposure) -> bool {
    exposure.live && exposure.exposed()
}

pub(super) async fn until_halt(engine: &EngineState, mut exposure: watch::Receiver<Arc<Exposure>>) {
    let mut executioner_publishing = true;
    loop {
        let killed = engine.switch_value(Switch::Kill);
        let draining = killed && holds_live(&exposure.borrow_and_update());
        if killed && !draining {
            return;
        }
        tokio::select! {
            () = engine.wait_for_control_change() => {}
            changed = exposure.changed(), if executioner_publishing => {
                executioner_publishing = changed.is_ok();
            }
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/server/engine/hold.rs"]
mod tests;
