use serde::{Deserialize, Serialize};

use crate::common::fees::{PUBLISHED_TARIFFS, Tariffs};

pub(crate) use super::validation::{Invalid, validate, validate_name};

pub(crate) const MAX_NAME_BYTES: usize = 48;
pub(crate) const MIN_HEARTBEAT_MS: u64 = 5;
pub(crate) const MAX_HEARTBEAT_MS: u64 = 1_000;
pub(crate) const MAX_LOT_MULTIPLIER: u32 = 100;
pub(crate) const MAX_SHARE_PERCENT: u32 = 100;
pub(crate) const MIN_ENTRY_STOP_LEAD_MINUTES: i64 = 5;
pub(crate) const MIN_MARGIN_PAD_PERCENT: u32 = 100;
pub(crate) const MAX_MARGIN_PAD_PERCENT: u32 = 500;
pub(crate) const MAX_BROKERAGE_PAISE: i64 = 1_000_000;
pub(crate) const MAX_MARGIN_REFRESH_SECONDS: u32 = 22_500;
pub(crate) const MAX_AGGRESSIVE_LIMIT_TICKS: u32 = 100;
pub(crate) const DECIDED_MIN_DAYS_TO_EXPIRY: u32 = 1;
pub(crate) const MIN_SELECTOR_REFRESH_MS: u64 = 10;
pub(crate) const MAX_SELECTOR_REFRESH_MS: u64 = 60_000;
pub(crate) const MAX_MIN_DAYS_TO_EXPIRY: u32 = 30;
pub(crate) const MIN_ORDER_STREAM_TAIL_MS: u64 = 1_000;
pub(crate) const MAX_ORDER_STREAM_TAIL_MS: u64 = 900_000;
pub(crate) const MAX_RETRY_ATTEMPTS: u32 = 10;
pub(crate) const OPERATOR_MINIMUM_HOLD_MS: u64 = 2_000;
pub(crate) const MAX_MINIMUM_HOLD_MS: u64 = 300_000;
pub(crate) const OPERATOR_DEPTH_PAD_PERCENT: u32 = 10;
pub(crate) const OPERATOR_QUOTE_BEFORE_DEPTH: bool = true;
pub(crate) const OPERATOR_QUOTE_BEFORE_ORDERS: bool = true;
pub(crate) const OPERATOR_TWENTY_LEVEL_FEED: bool = true;
pub(crate) const MAX_DEPTH_PAD_PERCENT: u32 = 90;
pub(crate) const MAX_NEAR_PERCENT: u32 = 99;
pub(crate) const MAX_NEAR_LINGER_MS: u64 = 300_000;
pub(crate) const DHAN_INTRADAY_SQUARE_OFF_MINUTE: i64 = 15 * 60 + 25;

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
    #[serde(default)]
    pub(crate) refresh_ms: Option<u64>,
    #[serde(default = "decided_min_days_to_expiry")]
    pub(crate) min_days_to_expiry: u32,
}

const fn decided_min_days_to_expiry() -> u32 {
    DECIDED_MIN_DAYS_TO_EXPIRY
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
    #[serde(default = "operator_depth_pad_percent")]
    pub(crate) depth_pad_percent: u32,
    #[serde(default)]
    pub(crate) near_percent: Option<u32>,
    #[serde(default)]
    pub(crate) near_linger_ms: Option<u64>,
    #[serde(default = "operator_twenty_level_feed")]
    pub(crate) twenty_level_feed: bool,
    #[serde(default)]
    pub(crate) twenty_level_confirmation: bool,
    #[serde(default)]
    pub(crate) twenty_level_decides: bool,
    #[serde(default)]
    pub(crate) twenty_level_exits: bool,
    #[serde(default = "operator_quote_before_depth")]
    pub(crate) quote_before_depth: bool,
}

const fn operator_twenty_level_feed() -> bool {
    OPERATOR_TWENTY_LEVEL_FEED
}

const fn operator_depth_pad_percent() -> u32 {
    OPERATOR_DEPTH_PAD_PERCENT
}

const fn operator_quote_before_depth() -> bool {
    OPERATOR_QUOTE_BEFORE_DEPTH
}

const fn operator_quote_before_orders() -> bool {
    OPERATOR_QUOTE_BEFORE_ORDERS
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct ExecutionSettings {
    pub(crate) box_versus_broker_delta: bool,
    pub(crate) lot_multiplier: u32,
    pub(crate) carry_overnight: bool,
    pub(crate) close_by_ist_minute: i64,
    #[serde(default)]
    pub(crate) entries_stop_ist_minute: Option<i64>,
    #[serde(default)]
    pub(crate) confirmation_poll_percent: Option<u32>,
    #[serde(default)]
    pub(crate) rewind_percent: Option<u32>,
    #[serde(default)]
    pub(crate) order_stream_tail_ms: Option<u64>,
    #[serde(default)]
    pub(crate) retry_percent: Option<u32>,
    #[serde(default)]
    pub(crate) retry_attempts: Option<u32>,
    pub(crate) order_type: OrderType,
    #[serde(default)]
    pub(crate) aggressive_limit_ticks: u32,
    pub(crate) validity: Validity,
    pub(crate) product: ProductKind,
    #[serde(default = "operator_quote_before_orders")]
    pub(crate) quote_before_orders: bool,
}

impl ExecutionSettings {
    pub(crate) fn entries_stop_minute(&self) -> i64 {
        self.entries_stop_ist_minute
            .unwrap_or(self.close_by_ist_minute)
    }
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
    #[serde(default = "operator_minimum_hold_ms")]
    pub(crate) minimum_hold_ms: u64,
    #[serde(default)]
    pub(crate) exit_depth_cover: Option<std::num::NonZeroU32>,
    #[serde(default)]
    pub(crate) prequote_percent: Option<u32>,
}

const fn operator_minimum_hold_ms() -> u64 {
    OPERATOR_MINIMUM_HOLD_MS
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

#[cfg(test)]
#[path = "../../tests/control/profiles.rs"]
mod tests;
