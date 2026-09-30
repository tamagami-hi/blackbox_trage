use crate::box_arbitrage::universe::Catalog;
use crate::box_arbitrage::universe::band::STRIKES_PER_SIDE;
use crate::box_arbitrage::universe::load::{Banded, build_option_universe};
use crate::dhan::dhan_rest_polls::Prices;
use crate::market_data::MarketState;
use crate::server::state::EngineState;

#[derive(Default)]
pub(super) struct DayUniverse {
    loaded_for: Option<String>,
    catalog: Option<Catalog>,
    market: Option<MarketState>,
    refused: Option<String>,
}

impl DayUniverse {
    pub(super) fn reset(&mut self) {
        *self = Self::default();
    }

    pub(super) fn loaded_for(&self, as_of: &str) -> bool {
        self.loaded_for.as_deref() == Some(as_of)
    }

    pub(super) fn load(&mut self, as_of: &str, catalog: Catalog) {
        *self = Self {
            loaded_for: Some(as_of.to_owned()),
            catalog: Some(catalog),
            market: None,
            refused: None,
        };
    }

    pub(super) fn awaiting_band(&self) -> Option<&Catalog> {
        if self.market.is_some() || self.refused.is_some() {
            return None;
        }
        self.catalog.as_ref()
    }

    pub(super) fn settle(
        &mut self,
        engine: &EngineState,
        polled: anyhow::Result<Prices>,
    ) -> Result<(), String> {
        let Some(catalog) = self.catalog.as_ref() else {
            return Err("no instrument catalog is loaded, so no band can be built".to_owned());
        };
        match build_option_universe(engine, catalog, polled) {
            Banded::Built(market) => {
                self.market = Some(*market);
                Ok(())
            }
            Banded::Retry(detail) => Err(detail),
            Banded::Final(detail) => {
                self.refused = Some(detail.clone());
                Err(detail)
            }
        }
    }

    pub(super) fn narrowed(&self) -> Option<(&Catalog, usize)> {
        let per_side = self.market.as_ref()?.per_side();
        let catalog = self.catalog.as_ref()?;
        (per_side != STRIKES_PER_SIDE).then_some((catalog, per_side))
    }

    pub(super) fn refused(&self) -> Option<&str> {
        self.refused.as_deref()
    }

    pub(super) fn market_mut(&mut self) -> Option<&mut MarketState> {
        self.market.as_mut()
    }
}

#[cfg(test)]
#[path = "../../../tests/server/engine/universe.rs"]
mod tests;
