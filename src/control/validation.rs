use super::profiles::{
    DHAN_INTRADAY_SQUARE_OFF_MINUTE, MAX_AGGRESSIVE_LIMIT_TICKS, MAX_BROKERAGE_PAISE,
    MAX_DEPTH_PAD_PERCENT, MAX_HEARTBEAT_MS, MAX_LOT_MULTIPLIER, MAX_MARGIN_PAD_PERCENT,
    MAX_MARGIN_REFRESH_SECONDS, MAX_MIN_DAYS_TO_EXPIRY, MAX_MINIMUM_HOLD_MS, MAX_NAME_BYTES,
    MAX_NEAR_LINGER_MS, MAX_NEAR_PERCENT, MAX_ORDER_STREAM_TAIL_MS, MAX_RETRY_ATTEMPTS,
    MAX_SELECTOR_REFRESH_MS, MAX_SHARE_PERCENT, MIN_ENTRY_STOP_LEAD_MINUTES, MIN_HEARTBEAT_MS,
    MIN_MARGIN_PAD_PERCENT, MIN_ORDER_STREAM_TAIL_MS, MIN_SELECTOR_REFRESH_MS, OrderType,
    ProductKind, Profile,
};
use crate::common::fees::MAX_MICRO_PERCENT;
use crate::market::session;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Invalid {
    NameEmpty,
    NameTooLong,
    HeartbeatOutOfRange,
    NearWatchIncomplete,
    NearWatchOutOfRange,
    NegativeMoney(&'static str),
    NoDirectionEnabled,
    LotMultiplierOutOfRange,
    UnconfirmedThresholdsUnset,
    UnconfirmedThresholdsOutOfOrder,
    OrderStreamTailUnset,
    OrderStreamTailOutOfRange,
    RetryUnset,
    RetryOutOfOrder,
    RetryAttemptsOutOfRange,
    PercentOutOfRange(&'static str),
    CloseByOutsideSession,
    CloseByTooLate,
    EntriesStopOutsideSession,
    EntriesStopAfterCloseBy,
    ExpirySafetyOutOfRange,
    MinimumHoldOutOfRange,
    DepthPadOutOfRange,
    TwentyLevelFeedDisabled,
    TwentyLevelDecidesUnconfirmed,
    QuoteOffUndecided,
    IntradayCarried,
    IntradayCloseByTooLate,
    MarketEntryRefused,
    TariffOutOfRange(&'static str),
    MarginRefreshOutOfRange,
    MarginPadUnset,
    MarginPadOutOfRange,
    AggressiveTicksOutOfRange,
    MinDaysToExpiryOutOfRange,
    SelectorRefreshUnset,
    SelectorRefreshOutOfRange,
}

impl Invalid {
    pub(crate) fn detail(self) -> String {
        match self {
            Self::NameEmpty => "a profile name cannot be empty".to_owned(),
            Self::NameTooLong => format!("a profile name is at most {MAX_NAME_BYTES} bytes"),
            Self::NearWatchIncomplete => "near_percent and near_linger_ms are set together or \
                 not at all: a box watched for being near needs both how near and how long"
                .to_owned(),
            Self::NearWatchOutOfRange => format!(
                "near_percent must be between 1 and {MAX_NEAR_PERCENT} (100 is qualifying, not \
                 near), and near_linger_ms at most {MAX_NEAR_LINGER_MS}"
            ),
            Self::HeartbeatOutOfRange => {
                format!("heartbeat_ms must be between {MIN_HEARTBEAT_MS} and {MAX_HEARTBEAT_MS}")
            }
            Self::NegativeMoney(field) => format!("{field} cannot be negative"),
            Self::MarketEntryRefused => {
                "order_type market is refused for entries: a box depends on four legs at known \
                 prices and the entry gate prices the limit it walked, so a market fill \
                 surrenders the only thing the strategy earns. Drains go at limits too, walked \
                 on Dhan's quote (ORD-1)"
                    .to_owned()
            }
            Self::NoDirectionEnabled => {
                "at least one of long_boxes or short_boxes must be enabled".to_owned()
            }
            Self::LotMultiplierOutOfRange => {
                format!("lot_multiplier must be between 1 and {MAX_LOT_MULTIPLIER}")
            }
            Self::UnconfirmedThresholdsUnset => "the two thresholds for a box whose legs are not \
                 all confirmed are not set; the first starts status reads and the second \
                 rewinds the box, and no timer stands in for them"
                .to_owned(),
            Self::UnconfirmedThresholdsOutOfOrder => format!(
                "confirmation_poll_percent must be 1 to {MAX_SHARE_PERCENT} and rewind_percent \
                 below it: both are the share of the box's expected net still left, so the \
                 box is checked before it is rewound"
            ),
            Self::OrderStreamTailUnset => "the order stream tail is not set; the order update \
                 socket stays open this long after the last tracked order ends, so a late \
                 update is still heard, and it has no default"
                .to_owned(),
            Self::OrderStreamTailOutOfRange => format!(
                "order_stream_tail_ms must be between {MIN_ORDER_STREAM_TAIL_MS} and \
                 {MAX_ORDER_STREAM_TAIL_MS} milliseconds"
            ),
            Self::RetryUnset => "the failed-leg retry is not set; retry_percent is the share of \
                 the expected net a box must still hold for a leg that could not fill to be \
                 placed again, and retry_attempts caps how often, and neither has a default"
                .to_owned(),
            Self::RetryOutOfOrder => format!(
                "retry_percent must be at most {MAX_SHARE_PERCENT} and above \
                 confirmation_poll_percent: a box is retried only while it holds more of its \
                 net than the level at which its legs are read"
            ),
            Self::RetryAttemptsOutOfRange => format!(
                "retry_attempts must be between 0 and {MAX_RETRY_ATTEMPTS}; 0 rewinds a box the \
                 first time a leg cannot fill"
            ),
            Self::PercentOutOfRange(field) => format!("{field} must be between 0 and 100"),
            Self::CloseByOutsideSession => {
                "close_by_ist_minute must fall inside the trading session".to_owned()
            }
            Self::CloseByTooLate => format!(
                "close_by_ist_minute must leave at least {MIN_ENTRY_STOP_LEAD_MINUTES} minutes \
                 before the market closes"
            ),
            Self::EntriesStopOutsideSession => {
                "entries_stop_ist_minute must fall inside the trading session".to_owned()
            }
            Self::EntriesStopAfterCloseBy => "entries_stop_ist_minute must be at or before \
                 close_by_ist_minute: no box may be entered once boxes are being closed"
                .to_owned(),
            Self::ExpirySafetyOutOfRange => {
                "expiry_safety_minutes must be between 0 and 360".to_owned()
            }
            Self::DepthPadOutOfRange => {
                format!("depth_pad_percent must be between 0 and {MAX_DEPTH_PAD_PERCENT}")
            }
            Self::TwentyLevelFeedDisabled => "20-level confirmation, decides and exits need \
                 twenty_level_feed on; disable them before turning the websocket off"
                .to_owned(),
            Self::TwentyLevelDecidesUnconfirmed => "twenty_level_decides needs \
                 twenty_level_confirmation on: the 20-level book decides only where it confirms"
                .to_owned(),
            Self::QuoteOffUndecided => "quote_before_orders off needs twenty_level_decides on: \
                 without Dhan's quote an order is priced only on the 20-level book, never on the \
                 5-level feed"
                .to_owned(),
            Self::IntradayCarried => "an intraday position is squared off by Dhan the same \
                 day, so an intraday profile cannot carry boxes overnight"
                .to_owned(),
            Self::IntradayCloseByTooLate => format!(
                "Dhan starts squaring off intraday positions at {:02}:{:02}, so an intraday \
                 profile's close-by must leave {MIN_ENTRY_STOP_LEAD_MINUTES} minutes before it",
                DHAN_INTRADAY_SQUARE_OFF_MINUTE / 60,
                DHAN_INTRADAY_SQUARE_OFF_MINUTE % 60
            ),
            Self::MinimumHoldOutOfRange => {
                format!("minimum_hold_ms must be between 0 and {MAX_MINIMUM_HOLD_MS} milliseconds")
            }
            Self::AggressiveTicksOutOfRange => format!(
                "aggressive_limit_ticks must be between 1 and {MAX_AGGRESSIVE_LIMIT_TICKS} for an \
                 aggressive limit: 0 would be the walked limit itself, and the ceiling guards \
                 against a typo that would land outside the exchange's price band"
            ),
            Self::SelectorRefreshUnset => "the selector refresh is not set; the selector \
                 rebuilds its strike windows on its own timer, and nothing is evaluated until \
                 that timer has a period"
                .to_owned(),
            Self::SelectorRefreshOutOfRange => format!(
                "refresh_ms must be between {MIN_SELECTOR_REFRESH_MS} and \
                 {MAX_SELECTOR_REFRESH_MS} milliseconds"
            ),
            Self::MinDaysToExpiryOutOfRange => format!(
                "min_days_to_expiry must be between 1 and {MAX_MIN_DAYS_TO_EXPIRY} trading days: \
                 0 would admit a chain expiring today, and most F&O underlyings are physically \
                 settled stock options, so a box entered on its expiry day becomes a delivery \
                 obligation hours later"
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
    match profile.selector.refresh_ms {
        None => return Err(Invalid::SelectorRefreshUnset),
        Some(every) if !(MIN_SELECTOR_REFRESH_MS..=MAX_SELECTOR_REFRESH_MS).contains(&every) => {
            return Err(Invalid::SelectorRefreshOutOfRange);
        }
        Some(_) => {}
    }
    if !(1..=MAX_MIN_DAYS_TO_EXPIRY).contains(&profile.selector.min_days_to_expiry) {
        return Err(Invalid::MinDaysToExpiryOutOfRange);
    }
    let watcher = &profile.watcher;
    if !(MIN_HEARTBEAT_MS..=MAX_HEARTBEAT_MS).contains(&watcher.heartbeat_ms) {
        return Err(Invalid::HeartbeatOutOfRange);
    }
    match (watcher.near_percent, watcher.near_linger_ms) {
        (None, None) => {}
        (Some(percent), Some(linger_ms)) => {
            if !(1..=MAX_NEAR_PERCENT).contains(&percent) || linger_ms > MAX_NEAR_LINGER_MS {
                return Err(Invalid::NearWatchOutOfRange);
            }
        }
        _ => return Err(Invalid::NearWatchIncomplete),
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

    let execution = &profile.execution;
    if execution.lot_multiplier == 0 || execution.lot_multiplier > MAX_LOT_MULTIPLIER {
        return Err(Invalid::LotMultiplierOutOfRange);
    }
    match (
        execution.confirmation_poll_percent,
        execution.rewind_percent,
    ) {
        (Some(poll), Some(rewind)) if (1..=MAX_SHARE_PERCENT).contains(&poll) && rewind < poll => {}
        (Some(_), Some(_)) => return Err(Invalid::UnconfirmedThresholdsOutOfOrder),
        _ => return Err(Invalid::UnconfirmedThresholdsUnset),
    }
    match (execution.retry_percent, execution.retry_attempts) {
        (Some(retry), Some(attempts)) => {
            let poll = execution
                .confirmation_poll_percent
                .unwrap_or(MAX_SHARE_PERCENT);
            if retry > MAX_SHARE_PERCENT || retry <= poll {
                return Err(Invalid::RetryOutOfOrder);
            }
            if attempts > MAX_RETRY_ATTEMPTS {
                return Err(Invalid::RetryAttemptsOutOfRange);
            }
        }
        _ => return Err(Invalid::RetryUnset),
    }
    match execution.order_stream_tail_ms {
        None => return Err(Invalid::OrderStreamTailUnset),
        Some(tail) if !(MIN_ORDER_STREAM_TAIL_MS..=MAX_ORDER_STREAM_TAIL_MS).contains(&tail) => {
            return Err(Invalid::OrderStreamTailOutOfRange);
        }
        Some(_) => {}
    }
    if execution.order_type == OrderType::Market {
        return Err(Invalid::MarketEntryRefused);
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
    if profile.watcher.depth_pad_percent > MAX_DEPTH_PAD_PERCENT {
        return Err(Invalid::DepthPadOutOfRange);
    }
    if !profile.watcher.twenty_level_feed
        && (profile.watcher.twenty_level_confirmation
            || profile.watcher.twenty_level_decides
            || profile.watcher.twenty_level_exits)
    {
        return Err(Invalid::TwentyLevelFeedDisabled);
    }
    if profile.watcher.twenty_level_decides && !profile.watcher.twenty_level_confirmation {
        return Err(Invalid::TwentyLevelDecidesUnconfirmed);
    }
    if !profile.execution.quote_before_orders && !profile.watcher.twenty_level_decides {
        return Err(Invalid::QuoteOffUndecided);
    }
    if exits.minimum_hold_ms > MAX_MINIMUM_HOLD_MS {
        return Err(Invalid::MinimumHoldOutOfRange);
    }
    if exits
        .prequote_percent
        .is_some_and(|percent| !(1..=100).contains(&percent))
    {
        return Err(Invalid::PercentOutOfRange("prequote_percent"));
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
    if let Some(stop) = execution.entries_stop_ist_minute {
        if !(open..=close).contains(&stop) {
            return Err(Invalid::EntriesStopOutsideSession);
        }
        if stop > execution.close_by_ist_minute {
            return Err(Invalid::EntriesStopAfterCloseBy);
        }
    }
    if execution.product == ProductKind::Intraday {
        if execution.carry_overnight {
            return Err(Invalid::IntradayCarried);
        }
        if DHAN_INTRADAY_SQUARE_OFF_MINUTE - execution.close_by_ist_minute
            < MIN_ENTRY_STOP_LEAD_MINUTES
        {
            return Err(Invalid::IntradayCloseByTooLate);
        }
    }
    Ok(())
}
