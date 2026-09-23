use super::summaries::Arm;
use crate::strategy::box_math::{Direction, EntryBudgets, ExitPolicy, FloorBasis};
use crate::strategy::fees::{DHAN_NSE_OPTIONS, RateCard};
use crate::strategy::money::{Money, Rate};
use crate::strategy::selector::ScanBand;

#[derive(Clone, Copy, Debug)]
pub(crate) struct WatcherConfig {
    pub(crate) band: ScanBand,
    pub(crate) lot_multiplier: u32,
    pub(crate) budgets: EntryBudgets,
    pub(crate) card: RateCard,
    pub(crate) exit: ExitPolicy,
    pub(crate) long_enabled: bool,
    pub(crate) short_enabled: bool,
    pub(crate) quantity_aware: bool,
}

impl WatcherConfig {
    pub(crate) fn from_env() -> Result<Self, &'static str> {
        let band = ScanBand::from_env().ok_or("BLACKBOX_SCAN_BAND is unset or not 1, 2 or 3")?;
        let long_enabled = flag("BLACKBOX_LONG_BOXES")?;
        let short_enabled = flag("BLACKBOX_SHORT_BOXES")?;
        if !long_enabled && !short_enabled {
            return Err("at least one of BLACKBOX_LONG_BOXES or BLACKBOX_SHORT_BOXES must be on");
        }

        Ok(Self {
            band,
            lot_multiplier: integer("BLACKBOX_LOT_MULTIPLIER")?,
            budgets: EntryBudgets {
                entry_gate: rupees("BLACKBOX_ENTRY_GATE_RUPEES")?,
                entry_slippage: rupees("BLACKBOX_ENTRY_SLIPPAGE_RUPEES")?,
                exit_slippage: rupees("BLACKBOX_EXIT_SLIPPAGE_RUPEES")?,
                safety_buffer: rupees("BLACKBOX_SAFETY_BUFFER_RUPEES")?,
            },
            card: DHAN_NSE_OPTIONS,
            exit: ExitPolicy {
                convergence_floor: rupees("BLACKBOX_CONVERGENCE_FLOOR_RUPEES")?,
                convergence_fraction: percent("BLACKBOX_CONVERGENCE_PERCENT")?,
                profit_capture_fraction: percent("BLACKBOX_PROFIT_CAPTURE_PERCENT")?,
                minimum_capture_fraction: percent("BLACKBOX_MIN_CAPTURE_PERCENT")?,
                minimum_exit_net: rupees("BLACKBOX_MIN_EXIT_NET_RUPEES")?,
                exit_slippage: rupees("BLACKBOX_EXIT_SLIPPAGE_RUPEES")?,
                floor_basis: floor_basis("BLACKBOX_EXIT_FLOOR_BASIS")?,
            },
            long_enabled,
            short_enabled,
            quantity_aware: flag("BLACKBOX_QUANTITY_AWARE")?,
        })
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

fn raw(name: &'static str) -> Result<String, &'static str> {
    match std::env::var(name) {
        Ok(value) if !value.trim().is_empty() => Ok(value.trim().to_owned()),
        _ => Err(name),
    }
}

fn flag(name: &'static str) -> Result<bool, &'static str> {
    match raw(name)?.as_str() {
        "1" | "true" | "on" | "yes" => Ok(true),
        "0" | "false" | "off" | "no" => Ok(false),
        _ => Err(name),
    }
}

fn integer(name: &'static str) -> Result<u32, &'static str> {
    raw(name)?
        .parse::<u32>()
        .map_err(|_| name)
        .and_then(|value| if value == 0 { Err(name) } else { Ok(value) })
}

fn percent(name: &'static str) -> Result<Rate, &'static str> {
    let value = raw(name)?.parse::<i64>().map_err(|_| name)?;
    if value < 0 {
        return Err(name);
    }
    Ok(Rate::new(i128::from(value), 100))
}

fn floor_basis(name: &'static str) -> Result<FloorBasis, &'static str> {
    match raw(name)?.as_str() {
        "realisable" => Ok(FloorBasis::RealisableNet),
        "net" => Ok(FloorBasis::Net),
        _ => Err(name),
    }
}

fn rupees(name: &'static str) -> Result<Money, &'static str> {
    let value = raw(name)?;
    let (whole, paise) = match value.split_once('.') {
        Some((whole, fraction)) if fraction.len() <= 2 && !fraction.is_empty() => {
            let scaled = format!("{fraction:0<2}");
            (whole, scaled.parse::<i64>().map_err(|_| name)?)
        }
        Some(_) => return Err(name),
        None => (value.as_str(), 0),
    };
    let whole = whole.parse::<i64>().map_err(|_| name)?;
    if whole < 0 || paise < 0 {
        return Err(name);
    }
    Money::from_rupees(whole)
        .add(Money::from_paise(paise))
        .ok_or(name)
}

#[cfg(test)]
#[path = "../../tests/watcher/config.rs"]
mod tests;
