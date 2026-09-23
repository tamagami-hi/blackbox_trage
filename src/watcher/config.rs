use std::time::Duration;

use super::summaries::Arm;
use crate::control::profiles::{Band, ExitFloor, Profile};
use crate::margin::cache::Product;
use crate::strategy::box_math::{Direction, EntryBudgets, ExitPolicy, FloorBasis};
use crate::strategy::fees::{DHAN_NSE_OPTIONS, RateCard};
use crate::strategy::money::{Money, Rate};
use crate::strategy::selector::ScanBand;

#[derive(Clone, Copy, Debug)]
pub(crate) struct WatcherConfig {
    pub(crate) band: ScanBand,
    pub(crate) heartbeat: Duration,
    pub(crate) lot_multiplier: u32,
    pub(crate) budgets: EntryBudgets,
    pub(crate) card: RateCard,
    pub(crate) exit: ExitPolicy,
    pub(crate) long_enabled: bool,
    pub(crate) short_enabled: bool,
    pub(crate) quantity_aware: bool,
    pub(crate) product: Product,
}

impl WatcherConfig {
    pub(crate) fn from_profile(profile: &Profile) -> Self {
        let watcher = profile.watcher;
        let exits = profile.exits;
        Self {
            band: match profile.selector.band {
                Band::One => ScanBand::One,
                Band::Two => ScanBand::Two,
                Band::Three => ScanBand::Three,
            },
            heartbeat: Duration::from_millis(watcher.heartbeat_ms),
            lot_multiplier: profile.execution.lot_multiplier,
            budgets: EntryBudgets {
                entry_gate: Money::from_paise(watcher.entry_gate_paise),
                entry_slippage: Money::from_paise(watcher.entry_slippage_paise),
                exit_slippage: Money::from_paise(watcher.exit_slippage_paise),
                safety_buffer: Money::from_paise(watcher.safety_buffer_paise),
            },
            card: DHAN_NSE_OPTIONS,
            exit: ExitPolicy {
                convergence_floor: Money::from_paise(exits.convergence_floor_paise),
                convergence_fraction: percent(exits.convergence_percent),
                profit_capture_fraction: percent(exits.profit_capture_percent),
                minimum_capture_fraction: percent(exits.minimum_capture_percent),
                minimum_exit_net: Money::from_paise(exits.minimum_exit_net_paise),
                exit_slippage: Money::from_paise(watcher.exit_slippage_paise),
                floor_basis: match exits.floor {
                    ExitFloor::RealisableNet => FloorBasis::RealisableNet,
                    ExitFloor::Net => FloorBasis::Net,
                },
            },
            long_enabled: watcher.long_boxes,
            short_enabled: watcher.short_boxes,
            quantity_aware: watcher.quantity_aware,
            product: Product::of(profile.execution.product),
        }
    }

    pub(crate) const fn authorising_arm(&self) -> Arm {
        if self.quantity_aware {
            Arm::DepthAware
        } else {
            Arm::TouchOnly
        }
    }

    pub(crate) fn directions(&self) -> Vec<Direction> {
        let mut enabled = Vec::with_capacity(2);
        if self.long_enabled {
            enabled.push(Direction::Long);
        }
        if self.short_enabled {
            enabled.push(Direction::Short);
        }
        enabled
    }
}

fn percent(value: u32) -> Rate {
    Rate::new(i128::from(value), 100)
}

#[cfg(test)]
#[path = "../../tests/watcher/config.rs"]
mod tests;
