use crate::common::fees::PUBLISHED_TARIFFS;
use crate::control::profiles::{
    Band, Duplication, ExecutionSettings, ExitFloor, ExitSettings, MarginSettings, MarginSource,
    OrderType, ProductKind, Profile, SelectorSettings, Validity, WatcherSettings,
};

pub(crate) fn sane() -> Profile {
    Profile {
        selector: SelectorSettings {
            band: Band::Two,
            refresh_ms: Some(50),
            min_days_to_expiry: 1,
        },
        margin: MarginSettings {
            entered_budget_paise: 50_000_000,
            authoritative_source: MarginSource::EnteredBudget,
            increase_with_realised_profit: false,
            decrease_with_realised_loss: false,
            refresh_seconds: 0,
            pad_percent: Some(100),
        },
        watcher: WatcherSettings {
            heartbeat_ms: 50,
            entry_gate_paise: 120_000,
            safety_buffer_paise: 15_000,
            entry_slippage_paise: 25_000,
            exit_slippage_paise: 25_000,
            entry_gate_per_unit_paise: 0,
            safety_buffer_per_unit_paise: 0,
            entry_slippage_per_unit_paise: 0,
            exit_slippage_per_unit_paise: 0,
            long_boxes: true,
            short_boxes: true,
            duplication: Duplication::HighestExpectedNet,
            quantity_aware: true,
            depth_pad_percent: 10,
            near_percent: None,
        },
        execution: ExecutionSettings {
            lot_multiplier: 1,
            carry_overnight: false,
            close_by_ist_minute: 15 * 60 + 15,
            entries_stop_ist_minute: None,
            confirmation_poll_percent: Some(80),
            rewind_percent: Some(10),
            order_stream_tail_ms: Some(30_000),
            retry_percent: Some(90),
            retry_attempts: Some(0),
            order_type: OrderType::Limit,
            aggressive_limit_ticks: 0,
            validity: Validity::Day,
            product: ProductKind::Margin,
        },
        exits: ExitSettings {
            convergence_floor_paise: 20_000,
            convergence_percent: 20,
            profit_capture_percent: 75,
            minimum_capture_percent: 75,
            minimum_exit_net_paise: 60_000,
            minimum_exit_net_per_unit_paise: 0,
            floor: ExitFloor::RealisableNet,
            expiry_safety_minutes: 45,
            minimum_hold_ms: 2_000,
            exit_depth_cover: None,
            prequote_percent: None,
        },
        tariffs: PUBLISHED_TARIFFS,
    }
}
