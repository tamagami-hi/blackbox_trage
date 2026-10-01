use std::time::Duration;

use super::deep_stage::StageTwo;
use super::pending::Shares;
use super::summaries::Arm;
use crate::box_arbitrage::strategy::box_math::{Direction, EntryBudgets, ExitPolicy, FloorBasis};
use crate::box_arbitrage::strategy::selector::ScanBand;
use crate::box_arbitrage::strategy::thresholds::PerUnit;
use crate::common::fees::RateCard;
use crate::common::money::{Money, Quantity, Rate};
use crate::control::profiles::{Band, Duplication, ExitFloor, ProductKind, Profile};

#[derive(Clone, Copy, Debug)]
pub(crate) struct WatcherConfig {
    pub(crate) band: ScanBand,
    pub(crate) heartbeat: Duration,
    pub(crate) lot_multiplier: u32,
    pub(crate) budgets: EntryBudgets,
    pub(crate) per_unit: PerUnit,
    pub(crate) card: RateCard,
    pub(crate) exit: ExitPolicy,
    pub(crate) long_enabled: bool,
    pub(crate) short_enabled: bool,
    pub(crate) quantity_aware: bool,
    pub(crate) duplication: Duplication,
    pub(crate) product: ProductKind,
    pub(crate) close_by_minute: i64,
    pub(crate) entries_stop_minute: i64,
    pub(crate) carry_overnight: bool,
    pub(crate) expiry_safety_minutes: i64,
    pub(crate) minimum_hold_ms: i64,
    pub(crate) prequote_ms: Option<i64>,
    pub(crate) depth_pad_percent: u32,
    pub(crate) shares: Option<Shares>,
    pub(crate) near: Option<NearWatch>,
    pub(crate) stage_two: StageTwo,
    pub(crate) depth_feed: bool,
    pub(crate) quote_before_depth: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct NearWatch {
    pub(crate) percent: u32,
    pub(crate) linger_ms: i64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct SessionClock {
    pub(crate) day: i64,
    pub(crate) minute: i64,
}

impl SessionClock {
    pub(crate) fn at(unix_seconds: i64) -> Self {
        Self {
            day: crate::market::clock::ist_day_number(unix_seconds),
            minute: crate::market::clock::second_of_ist_day(unix_seconds) / 60,
        }
    }

    pub(crate) const fn inside_expiry_window(self, expiry_day: i64, safety_minutes: i64) -> bool {
        self.day > expiry_day
            || (self.day == expiry_day
                && self.minute >= crate::market::session::CLOSE_MINUTE - safety_minutes)
    }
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
            per_unit: PerUnit {
                entry_gate: Money::from_paise(watcher.entry_gate_per_unit_paise),
                safety_buffer: Money::from_paise(watcher.safety_buffer_per_unit_paise),
                entry_slippage: Money::from_paise(watcher.entry_slippage_per_unit_paise),
                exit_slippage: Money::from_paise(watcher.exit_slippage_per_unit_paise),
                minimum_exit_net: Money::from_paise(exits.minimum_exit_net_per_unit_paise),
            },
            card: RateCard::of(&profile.tariffs),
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
                depth_cover: exits.exit_depth_cover,
                twenty_level_walk: watcher.twenty_level_exits,
            },
            long_enabled: watcher.long_boxes,
            short_enabled: watcher.short_boxes,
            quantity_aware: watcher.quantity_aware,
            duplication: watcher.duplication,
            product: profile.execution.product,
            close_by_minute: profile.execution.close_by_ist_minute,
            entries_stop_minute: profile.execution.entries_stop_minute(),
            carry_overnight: profile.execution.carry_overnight,
            expiry_safety_minutes: exits.expiry_safety_minutes,
            minimum_hold_ms: i64::try_from(exits.minimum_hold_ms).unwrap_or(i64::MAX),
            prequote_ms: exits.prequote_percent.and_then(|percent| {
                i64::try_from(exits.minimum_hold_ms.saturating_mul(u64::from(percent)) / 100).ok()
            }),
            depth_pad_percent: watcher.depth_pad_percent,
            near: watcher
                .near_percent
                .zip(watcher.near_linger_ms)
                .map(|(percent, linger_ms)| NearWatch {
                    percent,
                    linger_ms: i64::try_from(linger_ms).unwrap_or(i64::MAX),
                }),
            stage_two: StageTwo::of(
                watcher.twenty_level_confirmation,
                watcher.twenty_level_decides,
            ),
            depth_feed: watcher.twenty_level_feed,
            quote_before_depth: watcher.quote_before_depth,
            shares: match (
                profile.execution.retry_percent,
                profile.execution.confirmation_poll_percent,
                profile.execution.rewind_percent,
            ) {
                (Some(retry_percent), Some(poll_percent), Some(rewind_percent)) => Some(Shares {
                    retry_percent,
                    poll_percent,
                    rewind_percent,
                }),
                _ => None,
            },
        }
    }

    pub(crate) fn budgets_at(&self, quantity: Quantity) -> Option<EntryBudgets> {
        self.per_unit.budgets(&self.budgets, quantity)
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
#[path = "../../../tests/box_arbitrage/watcher/config.rs"]
mod tests;
