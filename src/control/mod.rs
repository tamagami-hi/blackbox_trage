pub(crate) mod profiles;
pub(crate) mod revisions;
pub(crate) mod switches;

pub(crate) use switches::{
    Authority, Environment, RunState, Settings, Switch, SwitchView, load, path, refusal, save, view,
};

#[cfg(test)]
#[path = "../../tests/support/profile_fixtures.rs"]
pub(crate) mod fixtures;
