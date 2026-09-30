pub(crate) mod latency;
pub(crate) mod leads;
pub(crate) mod limits;
pub(crate) mod rates;

use serde::Serialize;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Capability {
    Built,
    NotBuilt,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
pub(crate) struct Metric<T> {
    pub(crate) value: Option<T>,
    pub(crate) capability: Capability,
}

impl<T> Metric<T> {
    pub(crate) const fn measured(value: T) -> Self {
        Self {
            value: Some(value),
            capability: Capability::Built,
        }
    }

    pub(crate) const fn waiting() -> Self {
        Self {
            value: None,
            capability: Capability::Built,
        }
    }

    pub(crate) const fn not_built() -> Self {
        Self {
            value: None,
            capability: Capability::NotBuilt,
        }
    }

    pub(crate) fn from_option(value: Option<T>) -> Self {
        match value {
            Some(value) => Self::measured(value),
            None => Self::waiting(),
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct MetricsView {
    pub(crate) latency: latency::LatencyView,
    pub(crate) limits: limits::LimitsView,
}
