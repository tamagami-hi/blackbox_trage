pub(crate) mod profiles;
pub(crate) mod revisions;
pub(crate) mod switches;

pub(crate) use switches::{
    Authority, Environment, Settings, Switch, SwitchView, availability, load, locked, path, save,
    view,
};

#[cfg(test)]
#[path = "../../tests/support/profile_fixtures.rs"]
pub(crate) mod fixtures;
