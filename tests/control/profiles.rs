use super::*;
use crate::market::session;

use crate::control::fixtures::sane;

#[test]
fn a_sane_profile_validates() {
    assert_eq!(validate(&sane()), Ok(()));
    assert_eq!(validate_name("intraday"), Ok(()));
}

#[test]
fn the_depth_websocket_can_be_disabled_only_without_any_twenty_level_gate() {
    let profile = sane();
    let mut value = serde_json::to_value(profile).unwrap();
    value["watcher"]["twenty_level_feed"] = serde_json::json!(false);
    let off: Profile = serde_json::from_value(value.clone()).unwrap();
    assert!(!off.watcher.twenty_level_feed);
    assert_eq!(validate(&off), Ok(()));

    for key in [
        "twenty_level_confirmation",
        "twenty_level_decides",
        "twenty_level_exits",
    ] {
        let mut dependent = value.clone();
        dependent["watcher"][key] = serde_json::json!(true);
        let profile: Profile = serde_json::from_value(dependent).unwrap();
        assert!(validate(&profile).is_err(), "{key} requires the depth feed");
    }
}

#[test]
fn an_older_profile_keeps_its_depth_websocket_enabled_when_it_loads() {
    let mut value = serde_json::to_value(sane()).unwrap();
    value["watcher"]
        .as_object_mut()
        .unwrap()
        .remove("twenty_level_feed");
    let profile: Profile = serde_json::from_value(value).unwrap();
    assert!(profile.watcher.twenty_level_feed);
}

#[test]
fn a_name_must_be_present_and_bounded() {
    assert_eq!(validate_name("   "), Err(Invalid::NameEmpty));
    assert_eq!(validate_name(""), Err(Invalid::NameEmpty));
    let long = "x".repeat(MAX_NAME_BYTES + 1);
    assert_eq!(validate_name(&long), Err(Invalid::NameTooLong));
}

#[test]
fn a_heartbeat_outside_its_range_is_refused_rather_than_clamped() {
    let mut profile = sane();
    profile.watcher.heartbeat_ms = MIN_HEARTBEAT_MS - 1;
    assert_eq!(validate(&profile), Err(Invalid::HeartbeatOutOfRange));

    profile.watcher.heartbeat_ms = MAX_HEARTBEAT_MS + 1;
    assert_eq!(validate(&profile), Err(Invalid::HeartbeatOutOfRange));

    profile.watcher.heartbeat_ms = MAX_HEARTBEAT_MS;
    assert_eq!(validate(&profile), Ok(()));
}

#[test]
fn every_money_field_refuses_a_negative_amount_and_names_itself() {
    for (name, mutate) in [
        (
            "entry_gate_paise",
            (|p: &mut Profile| p.watcher.entry_gate_paise = -1) as fn(&mut Profile),
        ),
        ("safety_buffer_paise", |p| {
            p.watcher.safety_buffer_paise = -1
        }),
        ("entry_slippage_paise", |p| {
            p.watcher.entry_slippage_paise = -1
        }),
        ("exit_slippage_paise", |p| {
            p.watcher.exit_slippage_paise = -1
        }),
        ("entered_budget_paise", |p| {
            p.margin.entered_budget_paise = -1
        }),
        ("convergence_floor_paise", |p| {
            p.exits.convergence_floor_paise = -1
        }),
        ("minimum_exit_net_paise", |p| {
            p.exits.minimum_exit_net_paise = -1
        }),
    ] {
        let mut profile = sane();
        mutate(&mut profile);
        assert_eq!(
            validate(&profile),
            Err(Invalid::NegativeMoney(name)),
            "{name} must be refused when negative"
        );
    }
}

#[test]
fn a_profile_with_no_direction_cannot_enter_anything_and_is_refused() {
    let mut profile = sane();
    profile.watcher.long_boxes = false;
    profile.watcher.short_boxes = false;
    assert_eq!(validate(&profile), Err(Invalid::NoDirectionEnabled));

    profile.watcher.short_boxes = true;
    assert_eq!(validate(&profile), Ok(()));
}

#[test]
fn a_zero_lot_multiplier_would_size_a_box_at_nothing() {
    let mut profile = sane();
    profile.execution.lot_multiplier = 0;
    assert_eq!(validate(&profile), Err(Invalid::LotMultiplierOutOfRange));

    profile.execution.lot_multiplier = MAX_LOT_MULTIPLIER + 1;
    assert_eq!(validate(&profile), Err(Invalid::LotMultiplierOutOfRange));
}

#[test]
fn a_percentage_above_one_hundred_is_refused_with_its_field_named() {
    for (name, mutate) in [
        (
            "convergence_percent",
            (|p: &mut Profile| p.exits.convergence_percent = 101) as fn(&mut Profile),
        ),
        ("profit_capture_percent", |p| {
            p.exits.profit_capture_percent = 101
        }),
        ("minimum_capture_percent", |p| {
            p.exits.minimum_capture_percent = 101
        }),
        ("prequote_percent", |p| p.exits.prequote_percent = Some(0)),
        ("prequote_percent", |p| p.exits.prequote_percent = Some(101)),
    ] {
        let mut profile = sane();
        mutate(&mut profile);
        assert_eq!(validate(&profile), Err(Invalid::PercentOutOfRange(name)));
    }
}

#[test]
fn a_close_by_time_must_sit_inside_the_session_and_leave_time_to_execute() {
    let mut profile = sane();
    profile.execution.close_by_ist_minute = 8 * 60;
    assert_eq!(validate(&profile), Err(Invalid::CloseByOutsideSession));

    profile.execution.close_by_ist_minute = 16 * 60;
    assert_eq!(validate(&profile), Err(Invalid::CloseByOutsideSession));

    profile.execution.close_by_ist_minute = session::CLOSE_MINUTE;
    assert_eq!(
        validate(&profile),
        Err(Invalid::CloseByTooLate),
        "closing at the bell leaves no time to execute the close"
    );

    profile.execution.close_by_ist_minute = session::CLOSE_MINUTE - MIN_ENTRY_STOP_LEAD_MINUTES;
    assert_eq!(validate(&profile), Ok(()));
}

#[test]
fn an_expiry_safety_window_is_bounded() {
    let mut profile = sane();
    profile.exits.expiry_safety_minutes = 361;
    assert_eq!(validate(&profile), Err(Invalid::ExpirySafetyOutOfRange));

    profile.exits.expiry_safety_minutes = 0;
    assert_eq!(validate(&profile), Ok(()));
}

#[test]
fn every_refusal_explains_itself_in_words() {
    for invalid in [
        Invalid::NameEmpty,
        Invalid::NameTooLong,
        Invalid::HeartbeatOutOfRange,
        Invalid::NegativeMoney("entry_gate_paise"),
        Invalid::NoDirectionEnabled,
        Invalid::LotMultiplierOutOfRange,
        Invalid::UnconfirmedThresholdsUnset,
        Invalid::UnconfirmedThresholdsOutOfOrder,
        Invalid::PercentOutOfRange("convergence_percent"),
        Invalid::CloseByOutsideSession,
        Invalid::CloseByTooLate,
        Invalid::ExpirySafetyOutOfRange,
        Invalid::MinimumHoldOutOfRange,
        Invalid::DepthPadOutOfRange,
        Invalid::TwentyLevelDecidesUnconfirmed,
        Invalid::IntradayCarried,
        Invalid::IntradayCloseByTooLate,
        Invalid::MarketEntryRefused,
    ] {
        assert!(!invalid.detail().is_empty());
    }
}

#[test]
fn multiple_boxes_per_underlying_is_accepted_now_that_it_is_built() {
    let mut profile = sane();
    profile.watcher.duplication = Duplication::MultiplePerUnderlying;
    assert_eq!(
        validate(&profile),
        Ok(()),
        "EVAL-12 is built, so the setting is a control the evaluator honours"
    );
}

#[test]
fn a_market_order_type_is_refused_on_the_profile_that_prices_entries() {
    let mut profile = sane();
    profile.execution.order_type = OrderType::Market;
    assert_eq!(validate(&profile), Err(Invalid::MarketEntryRefused));
    let detail = Invalid::MarketEntryRefused.detail();
    assert!(detail.contains("entries"), "{detail}");
    assert!(
        detail.contains("Drains go at limits too"),
        "no order goes at market since ORD-1, so the refusal must not offer a drain one: {detail}"
    );

    profile.execution.order_type = OrderType::Limit;
    assert_eq!(validate(&profile), Ok(()));
}

#[test]
fn a_margin_refresh_longer_than_a_session_is_refused() {
    let mut profile = sane();
    profile.margin.refresh_seconds = MAX_MARGIN_REFRESH_SECONDS;
    assert_eq!(validate(&profile), Ok(()));
    profile.margin.refresh_seconds = MAX_MARGIN_REFRESH_SECONDS + 1;
    assert_eq!(validate(&profile), Err(Invalid::MarginRefreshOutOfRange));

    let saved: MarginSettings = serde_json::from_str(
        r#"{"entered_budget_paise": 100, "authoritative_source": "entered_budget",
            "increase_with_realised_profit": false, "decrease_with_realised_loss": false}"#,
    )
    .expect("a profile saved before the field existed still reads");
    assert_eq!(
        saved.refresh_seconds, 0,
        "and measures each width once per session"
    );
}

#[test]
fn an_aggressive_limit_without_ticks_is_refused_and_the_removed_dispatch_settings_still_load() {
    let mut saved = serde_json::to_value(sane()).expect("the fixture serialises");
    let execution = saved["execution"]
        .as_object_mut()
        .expect("execution is an object");
    execution.insert("buy_first_dispatch".to_owned(), serde_json::json!(false));
    execution.insert("leg_gap_ms".to_owned(), serde_json::json!(20));
    let read: Profile = serde_json::from_value(saved).expect("a profile saved before ENT-10 loads");
    assert_eq!(validate(&read), Ok(()));

    let mut profile = sane();
    profile.execution.order_type = OrderType::AggressiveLimit;
    profile.execution.aggressive_limit_ticks = 0;
    assert_eq!(
        validate(&profile),
        Err(Invalid::AggressiveTicksOutOfRange),
        "no allowance would be a plain limit wearing another name"
    );
    profile.execution.aggressive_limit_ticks = MAX_AGGRESSIVE_LIMIT_TICKS + 1;
    assert_eq!(validate(&profile), Err(Invalid::AggressiveTicksOutOfRange));
    profile.execution.aggressive_limit_ticks = 2;
    assert_eq!(validate(&profile), Ok(()));
}

#[test]
fn a_profile_without_a_margin_pad_admits_nothing_and_says_so() {
    let mut profile = sane();
    profile.margin.pad_percent = None;
    assert_eq!(validate(&profile), Err(Invalid::MarginPadUnset));

    profile.margin.pad_percent = Some(MIN_MARGIN_PAD_PERCENT - 1);
    assert_eq!(
        validate(&profile),
        Err(Invalid::MarginPadOutOfRange),
        "a pad under 100% would shrink the estimate it exists to inflate"
    );
    profile.margin.pad_percent = Some(MAX_MARGIN_PAD_PERCENT);
    assert_eq!(validate(&profile), Ok(()));

    let written: MarginSettings = serde_json::from_str(
        r#"{"entered_budget_paise":1,"authoritative_source":"entered_budget",
            "increase_with_realised_profit":false,"decrease_with_realised_loss":false}"#,
    )
    .expect("a profile saved before the pad existed still reads");
    assert_eq!(
        written.pad_percent, None,
        "and reads as unset, never as a guessed pad"
    );
}

#[test]
fn a_same_day_expiry_horizon_is_refused_and_one_trading_day_is_the_floor() {
    let mut profile = sane();
    profile.selector.min_days_to_expiry = 0;
    assert_eq!(validate(&profile), Err(Invalid::MinDaysToExpiryOutOfRange));

    profile.selector.min_days_to_expiry = 1;
    assert_eq!(validate(&profile), Ok(()));

    profile.selector.min_days_to_expiry = MAX_MIN_DAYS_TO_EXPIRY + 1;
    assert_eq!(validate(&profile), Err(Invalid::MinDaysToExpiryOutOfRange));
}

#[test]
fn a_profile_saved_before_the_horizon_existed_keeps_the_decided_one_day() {
    let mut stored = serde_json::to_value(sane()).unwrap();
    stored["selector"]
        .as_object_mut()
        .unwrap()
        .remove("min_days_to_expiry");

    let loaded: Profile = serde_json::from_value(stored).unwrap();

    assert_eq!(
        loaded.selector.min_days_to_expiry,
        DECIDED_MIN_DAYS_TO_EXPIRY
    );
}

#[test]
fn the_retry_is_required_and_sits_above_the_poll_share() {
    let mut profile = sane();
    profile.execution.retry_percent = None;
    assert_eq!(validate(&profile), Err(Invalid::RetryUnset));
    profile.execution.retry_percent = Some(90);
    profile.execution.retry_attempts = None;
    assert_eq!(validate(&profile), Err(Invalid::RetryUnset));

    profile.execution.retry_attempts = Some(2);
    profile.execution.retry_percent = Some(80);
    assert_eq!(
        validate(&profile),
        Err(Invalid::RetryOutOfOrder),
        "a retry at the poll share would place orders for a box already being read"
    );
    profile.execution.retry_percent = Some(101);
    assert_eq!(validate(&profile), Err(Invalid::RetryOutOfOrder));

    profile.execution.retry_percent = Some(90);
    profile.execution.retry_attempts = Some(MAX_RETRY_ATTEMPTS + 1);
    assert_eq!(validate(&profile), Err(Invalid::RetryAttemptsOutOfRange));
    profile.execution.retry_attempts = Some(0);
    assert_eq!(
        validate(&profile),
        Ok(()),
        "0 means a short leg rewinds the box"
    );
}

#[test]
fn the_order_stream_tail_is_required_and_bounded() {
    let mut profile = sane();
    profile.execution.order_stream_tail_ms = None;
    assert_eq!(validate(&profile), Err(Invalid::OrderStreamTailUnset));
    profile.execution.order_stream_tail_ms = Some(MIN_ORDER_STREAM_TAIL_MS - 1);
    assert_eq!(validate(&profile), Err(Invalid::OrderStreamTailOutOfRange));
    profile.execution.order_stream_tail_ms = Some(MAX_ORDER_STREAM_TAIL_MS + 1);
    assert_eq!(validate(&profile), Err(Invalid::OrderStreamTailOutOfRange));
    profile.execution.order_stream_tail_ms = Some(MIN_ORDER_STREAM_TAIL_MS);
    assert_eq!(validate(&profile), Ok(()));
}

#[test]
fn the_unconfirmed_leg_thresholds_are_required_and_the_rewind_sits_below_the_poll() {
    let mut profile = sane();
    profile.execution.rewind_percent = None;
    assert_eq!(validate(&profile), Err(Invalid::UnconfirmedThresholdsUnset));

    profile.execution.confirmation_poll_percent = Some(80);
    profile.execution.rewind_percent = Some(80);
    assert_eq!(
        validate(&profile),
        Err(Invalid::UnconfirmedThresholdsOutOfOrder),
        "a rewind at the poll level would rewind a box nobody checked"
    );

    profile.execution.confirmation_poll_percent = Some(101);
    profile.execution.rewind_percent = Some(10);
    assert_eq!(
        validate(&profile),
        Err(Invalid::UnconfirmedThresholdsOutOfOrder)
    );

    profile.execution.confirmation_poll_percent = Some(80);
    profile.execution.rewind_percent = Some(10);
    assert_eq!(validate(&profile), Ok(()));
}

#[test]
fn a_profile_saved_before_the_minimum_hold_reads_the_operators_two_seconds() {
    let mut saved = serde_json::to_value(sane()).expect("the fixture serialises");
    saved["exits"]
        .as_object_mut()
        .expect("exits is an object")
        .remove("minimum_hold_ms");
    let read: Profile = serde_json::from_value(saved).expect("an older profile still reads");
    assert_eq!(read.exits.minimum_hold_ms, 2_000);
    assert_eq!(validate(&read), Ok(()));
}

#[test]
fn a_minimum_hold_is_bounded_at_five_minutes() {
    let mut profile = sane();
    profile.exits.minimum_hold_ms = MAX_MINIMUM_HOLD_MS;
    assert_eq!(validate(&profile), Ok(()));
    profile.exits.minimum_hold_ms = MAX_MINIMUM_HOLD_MS + 1;
    assert_eq!(validate(&profile), Err(Invalid::MinimumHoldOutOfRange));
}

#[test]
fn an_intraday_profile_never_carries_and_closes_before_dhan_squares_off() {
    let mut profile = sane();
    profile.execution.product = ProductKind::Intraday;
    profile.execution.close_by_ist_minute = 15 * 60;
    assert_eq!(validate(&profile), Ok(()));

    profile.execution.carry_overnight = true;
    assert_eq!(validate(&profile), Err(Invalid::IntradayCarried));
    profile.execution.carry_overnight = false;

    profile.execution.close_by_ist_minute = 15 * 60 + 20;
    assert_eq!(
        validate(&profile),
        Ok(()),
        "Dhan squares intraday off at 15:25 (CLK-4), so a 15:20 close-by leaves its five minutes"
    );
    profile.execution.close_by_ist_minute = 15 * 60 + 21;
    assert_eq!(validate(&profile), Err(Invalid::IntradayCloseByTooLate));
}

#[test]
fn a_profile_saved_before_the_entry_stop_stops_entries_at_its_close_by() {
    let mut saved = serde_json::to_value(sane()).expect("the fixture serialises");
    saved["execution"]
        .as_object_mut()
        .expect("execution is an object")
        .remove("entries_stop_ist_minute");
    let read: Profile = serde_json::from_value(saved).expect("an older profile still reads");
    assert_eq!(read.execution.entries_stop_ist_minute, None);
    assert_eq!(
        read.execution.entries_stop_minute(),
        read.execution.close_by_ist_minute,
        "the profile's own close-by, as before CLK-3, not an invented minute"
    );
}

#[test]
fn the_entry_stop_falls_inside_the_session_and_at_or_before_the_close_by() {
    let mut profile = sane();
    profile.execution.close_by_ist_minute = 15 * 60 + 20;

    profile.execution.entries_stop_ist_minute = Some(15 * 60 + 10);
    assert_eq!(validate(&profile), Ok(()));
    assert_eq!(profile.execution.entries_stop_minute(), 15 * 60 + 10);
    profile.execution.entries_stop_ist_minute = Some(15 * 60 + 20);
    assert_eq!(validate(&profile), Ok(()), "at the close-by is allowed");

    profile.execution.entries_stop_ist_minute = Some(15 * 60 + 21);
    assert_eq!(validate(&profile), Err(Invalid::EntriesStopAfterCloseBy));
    profile.execution.entries_stop_ist_minute = Some(9 * 60);
    assert_eq!(validate(&profile), Err(Invalid::EntriesStopOutsideSession));
}

#[test]
fn a_profile_saved_before_the_depth_pad_reads_the_operators_ten_percent() {
    let mut saved = serde_json::to_value(sane()).expect("the fixture serialises");
    saved["watcher"]
        .as_object_mut()
        .expect("watcher is an object")
        .remove("depth_pad_percent");
    let read: Profile = serde_json::from_value(saved).expect("an older profile still reads");
    assert_eq!(read.watcher.depth_pad_percent, 10);

    let mut profile = sane();
    profile.watcher.depth_pad_percent = MAX_DEPTH_PAD_PERCENT;
    assert_eq!(validate(&profile), Ok(()));
    profile.watcher.depth_pad_percent = MAX_DEPTH_PAD_PERCENT + 1;
    assert_eq!(validate(&profile), Err(Invalid::DepthPadOutOfRange));
}

#[test]
fn the_twenty_level_book_decides_only_where_it_confirms_and_older_profiles_load_it_off() {
    let mut saved = serde_json::to_value(sane()).expect("the fixture serialises");
    saved["watcher"]
        .as_object_mut()
        .expect("watcher is an object")
        .remove("twenty_level_decides");
    let read: Profile = serde_json::from_value(saved).expect("an older profile still reads");
    assert!(!read.watcher.twenty_level_decides);

    let mut profile = sane();
    profile.watcher.twenty_level_decides = true;
    assert_eq!(
        validate(&profile),
        Err(Invalid::TwentyLevelDecidesUnconfirmed)
    );
    profile.watcher.twenty_level_confirmation = true;
    assert_eq!(validate(&profile), Ok(()));

    profile.watcher.twenty_level_decides = false;
    profile.execution.quote_before_orders = false;
    assert_eq!(
        validate(&profile),
        Err(Invalid::QuoteOffUndecided),
        "no order goes out on the 5-level feed's prices alone"
    );
    profile.watcher.twenty_level_decides = true;
    assert_eq!(validate(&profile), Ok(()));
}

#[test]
fn older_profiles_load_the_quote_before_20_level_on_and_the_other_new_switches_off() {
    let mut saved = serde_json::to_value(sane()).expect("the fixture serialises");
    let watcher = saved["watcher"]
        .as_object_mut()
        .expect("watcher is an object");
    watcher.remove("quote_before_depth");
    watcher.remove("twenty_level_exits");
    saved["execution"]
        .as_object_mut()
        .expect("execution is an object")
        .remove("quote_before_orders");
    saved["exits"]
        .as_object_mut()
        .expect("exits is an object")
        .remove("prequote_percent");

    let read: Profile = serde_json::from_value(saved).expect("an older profile still reads");

    assert!(
        read.watcher.quote_before_depth,
        "the operator decided it on"
    );
    assert!(
        read.execution.quote_before_orders,
        "the operator decided it on"
    );
    assert!(!read.watcher.twenty_level_exits);
    assert_eq!(read.exits.prequote_percent, None);
}

#[test]
fn the_near_watch_is_set_whole_or_not_at_all_and_inside_its_range() {
    let mut profile = sane();
    profile.watcher.near_percent = Some(80);
    assert_eq!(validate(&profile), Err(Invalid::NearWatchIncomplete));

    profile.watcher.near_linger_ms = Some(5_000);
    assert_eq!(validate(&profile), Ok(()));

    profile.watcher.near_percent = Some(100);
    assert_eq!(
        validate(&profile),
        Err(Invalid::NearWatchOutOfRange),
        "100% is qualifying, not near"
    );
    profile.watcher.near_percent = Some(80);
    profile.watcher.near_linger_ms = Some(MAX_NEAR_LINGER_MS + 1);
    assert_eq!(validate(&profile), Err(Invalid::NearWatchOutOfRange));
}
