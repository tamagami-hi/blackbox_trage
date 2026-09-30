use anyhow::{Context, Result};

use crate::control::profiles::Profile;

pub(super) fn profile() -> Result<Profile> {
    serde_json::from_value(serde_json::json!({
        "selector": { "band": "one", "refresh_ms": 1_000, "min_days_to_expiry": 1 },
        "margin": {
            "entered_budget_paise": 100_000_000_000_i64,
            "authoritative_source": "entered_budget",
            "increase_with_realised_profit": false,
            "decrease_with_realised_loss": false,
            "refresh_seconds": 0,
            "pad_percent": 100,
        },
        "watcher": {
            "heartbeat_ms": 50,
            "entry_gate_paise": 120_000,
            "safety_buffer_paise": 15_000,
            "entry_slippage_paise": 25_000,
            "exit_slippage_paise": 25_000,
            "long_boxes": true,
            "short_boxes": true,
            "duplication": "highest_expected_net",
            "quantity_aware": true,
            "depth_pad_percent": 10,
        },
        "execution": {
            "box_versus_broker_delta": false,
            "lot_multiplier": 1,
            "carry_overnight": false,
            "close_by_ist_minute": 1_439,
            "entries_stop_ist_minute": 1_439,
            "confirmation_poll_percent": 80,
            "rewind_percent": 10,
            "order_stream_tail_ms": 30_000,
            "retry_percent": 90,
            "retry_attempts": 1,
            "buy_first_dispatch": true,
            "leg_gap_ms": 0,
            "order_type": "limit",
            "aggressive_limit_ticks": 0,
            "validity": "day",
            "product": "margin",
        },
        "exits": {
            "convergence_floor_paise": 20_000,
            "convergence_percent": 20,
            "profit_capture_percent": 75,
            "minimum_capture_percent": 75,
            "minimum_exit_net_paise": 60_000,
            "floor": "realisable_net",
            "expiry_safety_minutes": 45,
            "minimum_hold_ms": 2_000,
        },
    }))
    .context("the bench profile does not read as a profile")
}
