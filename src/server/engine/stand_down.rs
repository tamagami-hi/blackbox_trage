use std::time::Duration;

use tokio::sync::watch;

use super::hold::holds_live;
use super::session::Session;
use crate::dhan::pacing::{Pacer, Stand};
use crate::server::state::EngineState;

const LOOK_EVERY: Duration = Duration::from_secs(1);

pub(super) const fn stand_of(killed: bool, live_held: bool) -> Stand {
    match (killed, live_held) {
        (false, _) => Stand::Open,
        (true, true) => Stand::Draining,
        (true, false) => Stand::Halted,
    }
}

pub(super) async fn run(
    engine: EngineState,
    mut sessions: watch::Receiver<Option<Session>>,
    pacer: Pacer,
) {
    let mut authority = engine.authority();
    let mut looks = tokio::time::interval(LOOK_EVERY);
    loop {
        let killed = authority.borrow_and_update().killed;
        let live_held = sessions
            .borrow_and_update()
            .as_ref()
            .is_some_and(|session| holds_live(&session.exposure.borrow()));
        pacer.stand(stand_of(killed, live_held));
        tokio::select! {
            changed = authority.changed() => {
                if changed.is_err() {
                    return;
                }
            }
            changed = sessions.changed() => {
                if changed.is_err() {
                    return;
                }
            }
            _ = looks.tick() => {}
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/server/engine/stand_down.rs"]
mod tests;
