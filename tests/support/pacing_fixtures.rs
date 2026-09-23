use crate::dhan_api::pacing::{Ceilings, Pacer, run};

pub(crate) fn idle() -> Pacer {
    let ceilings = Ceilings::documented().expect("the documented ceilings hold");
    let (pacer, scheduler) = Pacer::new(ceilings);
    drop(tokio::spawn(run(scheduler)));
    pacer
}
