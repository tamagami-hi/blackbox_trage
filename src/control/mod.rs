pub(crate) mod algorithm_refusals;
pub(crate) mod algorithms;
pub(crate) mod authority;
pub(crate) mod profiles;
pub(crate) mod revisions;
pub(crate) mod switches;
pub(crate) mod validation;

pub(crate) use algorithms::{ALGORITHMS, Algorithm};
pub(crate) use authority::{Authority, RunState};
pub(crate) use switches::{
    Environment, ORDER, Settings, Switch, SwitchView, deactivation_refusal, load, path, refusal,
    save, view,
};

#[cfg(test)]
#[path = "../../tests/support/profile_fixtures.rs"]
pub(crate) mod fixtures;
