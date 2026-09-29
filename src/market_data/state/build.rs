use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

use super::{MarketState, Retained, Sweep};
use crate::box_arbitrage::universe::band::Ladder;
use crate::dhan::instruments::master::{ChainKind, OptionContract, OptionType, UnderlyingKey};
use crate::dhan::instruments::spot::SpotInstrument;
use crate::market_data::contract::{
    ContractState, ContractTerms, SpotState, StrikePair, UnderlyingState,
};
use crate::market_data::coverage::{Coverage, SecondTally, UniverseReport};
use crate::market_data::routing::{Location, Route, wire_id};

impl MarketState {
    pub(crate) fn build(
        ladders: &BTreeMap<UnderlyingKey, Ladder>,
        spots: &BTreeMap<UnderlyingKey, SpotInstrument>,
        spot_units: &BTreeMap<UnderlyingKey, i64>,
        per_side: usize,
        held: &[OptionContract],
    ) -> (Self, UniverseReport) {
        let full = per_side * 2 + 1;
        let mut state = Self {
            underlyings: Vec::with_capacity(spots.len()),
            retained: Vec::new(),
            ladder_contracts: 0,
            routes: HashMap::with_capacity(spots.len() * (full * 2 + 1)),
            generation: 0,
            universe_version: 1,
            sequence: 0,
            total_contracts: 0,
            newest_update_us: None,
            dirty_contracts: Vec::new(),
            contract_marked: Vec::new(),
            dirty_spots: Vec::new(),
            spot_marked: Vec::new(),
            contract_changed: Vec::new(),
            spot_changed: Vec::new(),
            coverage: Coverage::default(),
            tally: SecondTally::default(),
            sweep: Sweep::default(),
            deep: BTreeMap::new(),
            deep_watched: BTreeSet::new(),
        };
        let mut report = UniverseReport {
            chains: ladders.len(),
            ..UniverseReport::default()
        };

        let mut contract_base = 0_usize;
        for (key, instrument) in spots {
            let Some(spot_id) = wire_id(&instrument.security_id) else {
                report.unroutable += 1;
                continue;
            };
            let ladder = ladders.get(key);
            let priced = spot_units.get(key).copied();
            let at = state.underlyings.len();

            let mut strikes = Vec::new();
            let mut atm = None;
            if let (Some(ladder), Some(spot)) = (ladder, priced) {
                report.priced += 1;
                atm = ladder.atm(spot);
                let selected = ladder.band(spot, per_side);
                if selected.len() < full {
                    report.short.push((key.clone(), selected.len()));
                }
                strikes.reserve(selected.len());
                for strike_units in selected {
                    let Some((call, put)) = ladder.pair_at(strike_units) else {
                        continue;
                    };
                    let (Some(call_id), Some(put_id)) = (wire_id(call), wire_id(put)) else {
                        report.unroutable += 1;
                        continue;
                    };
                    let strike_at = strikes.len();
                    let terms = ContractTerms {
                        lot_size: ladder.lot_size,
                        tick_size_units: ladder.tick_size_units,
                        freeze_quantity: ladder.freeze_quantity,
                    };
                    strikes.push(StrikePair {
                        strike_units,
                        call: ContractState::empty(
                            ladder.segment,
                            call_id,
                            OptionType::Call,
                            terms,
                        ),
                        put: ContractState::empty(ladder.segment, put_id, OptionType::Put, terms),
                    });
                    for (side, (id, option_type)) in
                        [(call_id, OptionType::Call), (put_id, OptionType::Put)]
                            .into_iter()
                            .enumerate()
                    {
                        state.register(
                            Route {
                                segment: ladder.segment,
                                security_id: id,
                            },
                            Location::Contract {
                                underlying: at,
                                strike: strike_at,
                                option_type,
                                flat: contract_base + strike_at * 2 + side,
                            },
                            &mut report,
                        );
                    }
                }
            } else if ladder.is_some() {
                report.unpriced.push(key.clone());
            }

            let strike_count = strikes.len();
            report.legs += strike_count * 2;
            state.register(
                Route {
                    segment: instrument.segment,
                    security_id: spot_id,
                },
                Location::Spot { underlying: at },
                &mut report,
            );
            state.underlyings.push(UnderlyingState {
                key: key.clone(),
                symbol: Arc::from(key.symbol.as_str()),
                expiry: ladder
                    .map_or_else(|| Arc::from(""), |ladder| Arc::from(ladder.expiry.as_str())),
                kind: ladder.map_or(ChainKind::Index, |ladder| ladder.kind),
                lot_size: ladder.map_or(0, |ladder| ladder.lot_size),
                strike_step_units: ladder.map_or(0, |ladder| ladder.step_units),
                subscribed_atm_units: atm,
                contract_base,
                spot: SpotState::seeded(instrument, spot_id, priced),
                strikes,
            });
            contract_base += strike_count * 2;
        }

        state.ladder_contracts = contract_base;
        state.retain(held, &mut report);
        contract_base += state.retained.len();
        state.total_contracts = contract_base;
        state.contract_marked = vec![false; contract_base];
        state.spot_marked = vec![false; state.underlyings.len()];
        state.dirty_contracts = Vec::with_capacity(contract_base);
        state.dirty_spots = Vec::with_capacity(state.underlyings.len());
        state.contract_changed = vec![0; contract_base];
        state.spot_changed = vec![0; state.underlyings.len()];

        (state, report)
    }

    fn retain(&mut self, held: &[OptionContract], report: &mut UniverseReport) {
        for contract in held {
            let Some(id) = wire_id(&contract.security_id) else {
                report.unroutable += 1;
                continue;
            };
            let route = Route {
                segment: contract.segment,
                security_id: id,
            };
            if self.routes.contains_key(&route) {
                continue;
            }
            let at = self.retained.len();
            self.routes.insert(route, Location::Retained { at });
            self.retained.push(Retained {
                strike_units: contract.strike_units,
                contract: ContractState::empty(
                    contract.segment,
                    id,
                    contract.option_type,
                    ContractTerms {
                        lot_size: contract.lot_size,
                        tick_size_units: contract.tick_size_units,
                        freeze_quantity: contract.freeze_quantity,
                    },
                ),
            });
        }
        report.retained = self.retained.len();
    }

    fn register(&mut self, route: Route, location: Location, report: &mut UniverseReport) {
        if self.routes.insert(route, location).is_some() {
            report.duplicate_routes += 1;
        }
    }
}
