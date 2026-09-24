use serde::{Deserialize, Serialize};

use crate::market::session;
use crate::strategy::fees::{MAX_MICRO_PERCENT, PUBLISHED_TARIFFS, Tariffs};

pub(crate) const MAX_NAME_BYTES: usize = 48;
pub(crate) const MIN_HEARTBEAT_MS: u64 = 5;
pub(crate) const MAX_HEARTBEAT_MS: u64 = 1_000;
pub(crate) const MAX_LOT_MULTIPLIER: u32 = 100;
pub(crate) const MAX_POSTBACK_WAIT_MS: u64 = 60_000;
pub(crate) const MIN_ENTRY_STOP_LEAD_MINUTES: i64 = 5;
pub(crate) const MIN_MARGIN_PAD_PERCENT: u32 = 100;
pub(crate) const MAX_MARGIN_PAD_PERCENT: u32 = 500;
pub(crate) const MAX_BROKERAGE_PAISE: i64 = 1_000_000;
pub(crate) const MAX_MARGIN_REFRESH_SECONDS: u32 = 22_500;
pub(crate) const MAX_LEG_GAP_MS: u64 = 20;
pub(crate) const MAX_AGGRESSIVE_LIMIT_TICKS: u32 = 100;

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Band {
    One,
    Two,
    Three,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum MarginSource {
    EnteredBudget,
    AccountMargin,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Duplication {
    MultiplePerUnderlying,
    HighestExpectedNet,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum OrderType {
    Limit,
    AggressiveLimit,
    Market,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ProductKind {
    Margin,
    Intraday,
}

impl ProductKind {
    pub(crate) const fn wire(self) -> &'static str {
        match self {
            Self::Margin => "MARGIN",
            Self::Intraday => "INTRADAY",
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Validity {
    Day,
    Ioc,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ExitFloor {
    RealisableNet,
    Net,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct SelectorSettings {
    pub(crate) band: Band,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct MarginSettings {
    pub(crate) entered_budget_paise: i64,
    pub(crate) authoritative_source: MarginSource,
    pub(crate) increase_with_realised_profit: bool,
    pub(crate) decrease_with_realised_loss: bool,
    #[serde(default)]
    pub(crate) refresh_seconds: u32,
    #[serde(default)]
    pub(crate) pad_percent: Option<u32>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct WatcherSettings {
    pub(crate) heartbeat_ms: u64,
    pub(crate) entry_gate_paise: i64,
    pub(crate) safety_buffer_paise: i64,
    pub(crate) entry_slippage_paise: i64,
    pub(crate) exit_slippage_paise: i64,
    #[serde(default)]
    pub(crate) entry_gate_per_unit_paise: i64,
    #[serde(default)]
    pub(crate) safety_buffer_per_unit_paise: i64,
    #[serde(default)]
    pub(crate) entry_slippage_per_unit_paise: i64,
    #[serde(default)]
    pub(crate) exit_slippage_per_unit_paise: i64,
    pub(crate) long_boxes: bool,
    pub(crate) short_boxes: bool,
    pub(crate) duplication: Duplication,
    pub(crate) quantity_aware: bool,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct ExecutionSettings {
    pub(crate) box_versus_broker_delta: bool,
    pub(crate) lot_multiplier: u32,
    pub(crate) carry_overnight: bool,
    pub(crate) close_by_ist_minute: i64,
    pub(crate) immediate_partial_unwind: bool,
    pub(crate) rest_confirmation_fallback: bool,
    pub(crate) postback_wait_ms: u64,
    pub(crate) buy_first_dispatch: bool,
    #[serde(default)]
    pub(crate) leg_gap_ms: u64,
    pub(crate) order_type: OrderType,
    #[serde(default)]
    pub(crate) aggressive_limit_ticks: u32,
    pub(crate) validity: Validity,
    pub(crate) product: ProductKind,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct ExitSettings {
    pub(crate) convergence_floor_paise: i64,
    pub(crate) convergence_percent: u32,
    pub(crate) profit_capture_percent: u32,
    pub(crate) minimum_capture_percent: u32,
    pub(crate) minimum_exit_net_paise: i64,
    #[serde(default)]
    pub(crate) minimum_exit_net_per_unit_paise: i64,
    pub(crate) floor: ExitFloor,
    pub(crate) expiry_safety_minutes: i64,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct Profile {
    pub(crate) selector: SelectorSettings,
    pub(crate) margin: MarginSettings,
    pub(crate) watcher: WatcherSettings,
    pub(crate) execution: ExecutionSettings,
    pub(crate) exits: ExitSettings,
    #[serde(default = "published_tariffs")]
    pub(crate) tariffs: Tariffs,
}

fn published_tariffs() -> Tariffs {
    PUBLISHED_TARIFFS
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Invalid {
    NameEmpty,
    NameTooLong,
    HeartbeatOutOfRange,
    NegativeMoney(&'static str),
    NoDirectionEnabled,
    LotMultiplierOutOfRange,
    PostbackWaitOutOfRange,
    PercentOutOfRange(&'static str),
    CloseByOutsideSession,
    CloseByTooLate,
    ExpirySafetyOutOfRange,
    DuplicationNotBuilt,
    MarketEntryRefused,
    TariffOutOfRange(&'static str),
    MarginRefreshOutOfRange,
    MarginPadUnset,
    MarginPadOutOfRange,
    LegGapOutOfRange,
    AggressiveTicksOutOfRange,
}

impl Invalid {
    pub(crate) fn detail(self) -> String {
        match self {
            Self::NameEmpty => "a profile name cannot be empty".to_owned(),
            Self::NameTooLong => format!("a profile name is at most {MAX_NAME_BYTES} bytes"),
            Self::HeartbeatOutOfRange => {
                format!("heartbeat_ms must be between {MIN_HEARTBEAT_MS} and {MAX_HEARTBEAT_MS}")
            }
            Self::NegativeMoney(field) => format!("{field} cannot be negative"),
            Self::MarketEntryRefused => {
                "order_type market is refused for entries: a box depends on four legs at known \
                 prices and the entry gate prices the limit it walked, so a market fill \
                 surrenders the only thing the strategy earns. A drain exit may use one, \
                 because getting out matters more than the price there"
                    .to_owned()
            }
            Self::DuplicationNotBuilt => {
                "multiple_per_underlying is not built: the evaluator keeps one best box per \
                 underlying and no document specifies the per-underlying cap the other mode \
                 needs, so accepting it would be a control nothing honours"
                    .to_owned()
            }
            Self::NoDirectionEnabled => {
                "at least one of long_boxes or short_boxes must be enabled".to_owned()
            }
            Self::LotMultiplierOutOfRange => {
                format!("lot_multiplier must be between 1 and {MAX_LOT_MULTIPLIER}")
            }
            Self::PostbackWaitOutOfRange => {
                format!("postback_wait_ms must be at most {MAX_POSTBACK_WAIT_MS}")
            }
            Self::PercentOutOfRange(field) => format!("{field} must be between 0 and 100"),
            Self::CloseByOutsideSession => {
                "close_by_ist_minute must fall inside the trading session".to_owned()
            }
            Self::CloseByTooLate => format!(
                "close_by_ist_minute must leave at least {MIN_ENTRY_STOP_LEAD_MINUTES} minutes \
                 before the market closes"
            ),
            Self::ExpirySafetyOutOfRange => {
                "expiry_safety_minutes must be between 0 and 360".to_owned()
            }
            Self::LegGapOutOfRange => {
                format!("leg_gap_ms must be between 0 and {MAX_LEG_GAP_MS}")
            }
            Self::AggressiveTicksOutOfRange => format!(
                "aggressive_limit_ticks must be between 1 and {MAX_AGGRESSIVE_LIMIT_TICKS} for an \
                 aggressive limit: 0 would be the walked limit itself, and the ceiling guards \
                 against a typo that would land outside the exchange's price band"
            ),
            Self::MarginPadUnset => "the margin pad is not set; the rotating margin table \
                 is a one-lot estimate, and the pad is the operator's allowance for how \
                 wrong it may be, so nothing is admitted without it"
                .to_owned(),
            Self::MarginPadOutOfRange => format!(
                "the margin pad must be between {MIN_MARGIN_PAD_PERCENT}% and \
                 {MAX_MARGIN_PAD_PERCENT}% of the estimate"
            ),
            Self::MarginRefreshOutOfRange => format!(
                "refresh_seconds must be at most {MAX_MARGIN_REFRESH_SECONDS}, one trading session; \
                 0 measures each width once per session"
            ),
            Self::TariffOutOfRange(field) => format!(
                "{field} is outside what a statutory charge can be. Rates are micro-percent, \
                 so 0.15% is 150000 and 18% is 18000000; a value entered as a fraction rather \
                 than a percentage prices every box wrongly and quietly"
            ),
        }
    }
}

pub(crate) fn validate_name(name: &str) -> Result<(), Invalid> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err(Invalid::NameEmpty);
    }
    if trimmed.len() > MAX_NAME_BYTES {
        return Err(Invalid::NameTooLong);
    }
    Ok(())
}

pub(crate) fn validate(profile: &Profile) -> Result<(), Invalid> {
    let watcher = &profile.watcher;
    if !(MIN_HEARTBEAT_MS..=MAX_HEARTBEAT_MS).contains(&watcher.heartbeat_ms) {
        return Err(Invalid::HeartbeatOutOfRange);
    }
    for (field, value) in [
        ("entry_gate_paise", watcher.entry_gate_paise),
        ("safety_buffer_paise", watcher.safety_buffer_paise),
        ("entry_slippage_paise", watcher.entry_slippage_paise),
        ("exit_slippage_paise", watcher.exit_slippage_paise),
        (
            "entry_gate_per_unit_paise",
            watcher.entry_gate_per_unit_paise,
        ),
        (
            "safety_buffer_per_unit_paise",
            watcher.safety_buffer_per_unit_paise,
        ),
        (
            "entry_slippage_per_unit_paise",
            watcher.entry_slippage_per_unit_paise,
        ),
        (
            "exit_slippage_per_unit_paise",
            watcher.exit_slippage_per_unit_paise,
        ),
        ("entered_budget_paise", profile.margin.entered_budget_paise),
        (
            "convergence_floor_paise",
            profile.exits.convergence_floor_paise,
        ),
        (
            "minimum_exit_net_paise",
            profile.exits.minimum_exit_net_paise,
        ),
        (
            "minimum_exit_net_per_unit_paise",
            profile.exits.minimum_exit_net_per_unit_paise,
        ),
    ] {
        if value < 0 {
            return Err(Invalid::NegativeMoney(field));
        }
    }
    if profile.margin.refresh_seconds > MAX_MARGIN_REFRESH_SECONDS {
        return Err(Invalid::MarginRefreshOutOfRange);
    }
    match profile.margin.pad_percent {
        None => return Err(Invalid::MarginPadUnset),
        Some(pad) if !(MIN_MARGIN_PAD_PERCENT..=MAX_MARGIN_PAD_PERCENT).contains(&pad) => {
            return Err(Invalid::MarginPadOutOfRange);
        }
        Some(_) => {}
    }
    if !watcher.long_boxes && !watcher.short_boxes {
        return Err(Invalid::NoDirectionEnabled);
    }
    if watcher.duplication == Duplication::MultiplePerUnderlying {
        return Err(Invalid::DuplicationNotBuilt);
    }

    let execution = &profile.execution;
    if execution.lot_multiplier == 0 || execution.lot_multiplier > MAX_LOT_MULTIPLIER {
        return Err(Invalid::LotMultiplierOutOfRange);
    }
    if execution.postback_wait_ms > MAX_POSTBACK_WAIT_MS {
        return Err(Invalid::PostbackWaitOutOfRange);
    }
    if execution.order_type == OrderType::Market {
        return Err(Invalid::MarketEntryRefused);
    }
    if execution.leg_gap_ms > MAX_LEG_GAP_MS {
        return Err(Invalid::LegGapOutOfRange);
    }
    if execution.order_type == OrderType::AggressiveLimit
        && !(1..=MAX_AGGRESSIVE_LIMIT_TICKS).contains(&execution.aggressive_limit_ticks)
    {
        return Err(Invalid::AggressiveTicksOutOfRange);
    }

    let exits = &profile.exits;
    for (field, value) in [
        ("convergence_percent", exits.convergence_percent),
        ("profit_capture_percent", exits.profit_capture_percent),
        ("minimum_capture_percent", exits.minimum_capture_percent),
    ] {
        if value > 100 {
            return Err(Invalid::PercentOutOfRange(field));
        }
    }
    if !(0..=360).contains(&exits.expiry_safety_minutes) {
        return Err(Invalid::ExpirySafetyOutOfRange);
    }

    let tariffs = &profile.tariffs;
    if !(0..=MAX_BROKERAGE_PAISE).contains(&tariffs.brokerage_per_order_paise) {
        return Err(Invalid::TariffOutOfRange("brokerage_per_order_paise"));
    }
    for (field, value) in [
        (
            "sell_securities_transaction_tax",
            tariffs.sell_securities_transaction_tax,
        ),
        ("exchange_transaction", tariffs.exchange_transaction),
        ("investor_protection_fund", tariffs.investor_protection_fund),
        ("securities_board", tariffs.securities_board),
        ("buy_stamp_duty", tariffs.buy_stamp_duty),
        ("goods_and_services_tax", tariffs.goods_and_services_tax),
    ] {
        if !(0..=MAX_MICRO_PERCENT).contains(&value) {
            return Err(Invalid::TariffOutOfRange(field));
        }
    }

    let open = session::OPEN_MINUTE;
    let close = session::CLOSE_MINUTE;
    if !(open..=close).contains(&execution.close_by_ist_minute) {
        return Err(Invalid::CloseByOutsideSession);
    }
    if close - execution.close_by_ist_minute < MIN_ENTRY_STOP_LEAD_MINUTES {
        return Err(Invalid::CloseByTooLate);
    }
    Ok(())
}

#[cfg(test)]
#[path = "../../tests/control/profiles.rs"]
mod tests;
