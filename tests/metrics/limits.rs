use super::*;

use crate::market::clock::{self, day_number_of};
use crate::metrics::Capability;

fn noon_on(date: &str) -> i64 {
    day_number_of(date).unwrap() * clock::SECONDS_PER_DAY - clock::IST_OFFSET_SECONDS + 12 * 3600
}

#[test]
fn a_consent_counts_against_both_the_consent_cap_and_the_rest_total() {
    let now = noon_on("2026-09-21");
    let mut limits = Limits::default();
    limits.record_consent(now);
    limits.record_consent(now);

    assert_eq!(limits.consents(), 2);
    let view = limits.view(now);
    assert_eq!(view.total_polls.value, Some(2));
    let consents = view.rows.iter().find(|row| row.key == "consents").unwrap();
    assert_eq!(consents.used.value, Some(2));
    assert_eq!(consents.cap, CONSENTS_PER_DAY);
    assert_eq!(consents.source, Source::Observed);
}

#[test]
fn a_rest_call_that_is_not_a_consent_leaves_the_consent_count_alone() {
    let now = noon_on("2026-09-21");
    let mut limits = Limits::default();
    limits.record_rest_call(now);
    limits.record_consent(now);

    assert_eq!(limits.consents(), 1);
    assert_eq!(limits.view(now).total_polls.value, Some(2));
}

#[test]
fn counters_reset_when_the_ist_day_rolls_over() {
    let monday = noon_on("2026-09-21");
    let tuesday = noon_on("2026-09-22");
    let mut limits = Limits::default();
    for _ in 0..5 {
        limits.record_consent(monday);
    }
    assert_eq!(limits.consents(), 5);

    limits.record_consent(tuesday);
    assert_eq!(
        limits.consents(),
        1,
        "a new IST day must start the consent budget again"
    );
    assert_eq!(limits.view(tuesday).total_polls.value, Some(1));
}

#[test]
fn the_view_reports_zero_for_a_stale_day_rather_than_yesterdays_count() {
    let monday = noon_on("2026-09-21");
    let tuesday = noon_on("2026-09-22");
    let mut limits = Limits::default();
    limits.record_consent(monday);

    let view = limits.view(tuesday);
    assert_eq!(view.total_polls.value, Some(0));
    assert_eq!(view.trading_day, "2026-09-22");
}

#[test]
fn exhausted_is_inclusive_so_the_cap_itself_blocks() {
    assert!(!exhausted(24, CONSENTS_PER_DAY));
    assert!(exhausted(25, CONSENTS_PER_DAY));
    assert!(exhausted(26, CONSENTS_PER_DAY));
}

#[test]
fn data_calls_and_order_polls_read_what_the_pacer_granted() {
    let now = noon_on("2026-09-21");
    let bare = Limits::default().view(now);
    for key in ["data_per_second", "data_per_day"] {
        let row = bare.rows.iter().find(|row| row.key == key).unwrap();
        assert_eq!(
            row.used.value, None,
            "{key} is unknown until the pacer is read"
        );
    }

    let view = bare.with_api(crate::dhan::usage::Usage {
        throttled_today: [0; 4],
        data_this_second: 2,
        data_today: 40,
        order_polls_today: 7,
    });
    let used = |key: &str| {
        view.rows
            .iter()
            .find(|row| row.key == key)
            .and_then(|row| row.used.value)
    };
    assert_eq!(used("data_per_second"), Some(2));
    assert_eq!(used("data_per_day"), Some(40));
    assert_eq!(view.order_polls.value, Some(7));
    assert_eq!(view.order_polls.capability, Capability::Built);
}

#[test]
fn a_quote_poll_counts_against_the_quote_cap_without_inflating_the_rest_total() {
    let now = noon_on("2026-09-21");
    let mut limits = Limits::default();
    limits.record_quote_call(now);
    limits.record_quote_call(now);

    let view = limits.view(now);
    let quotes = view
        .rows
        .iter()
        .find(|row| row.key == "quotes_per_second")
        .unwrap();

    assert_eq!(quotes.used.capability, Capability::Built);
    assert_eq!(
        quotes.used.value,
        Some(2),
        "the spot poll and the pre-trade stage both spend this cap, so it needs a real reading"
    );
    assert_eq!(
        quotes.window, "per 1.2 s",
        "the row must say what the pacer enforces, not the documented 1 a second"
    );
    let non_trading = view
        .rows
        .iter()
        .find(|row| row.key == "non_trading_per_second")
        .unwrap();
    assert_eq!(
        non_trading.used.value,
        Some(0),
        "a quote poll is not a non-trading call and must not be double counted"
    );
}

#[test]
fn the_universe_rows_are_waiting_until_a_band_is_assembled() {
    let now = noon_on("2026-09-21");
    let mut limits = Limits::default();
    let row_for = |view: &LimitsView, key: &str| {
        view.rows
            .iter()
            .find(|row| row.key == key)
            .unwrap_or_else(|| panic!("{key} row is missing"))
            .used
    };

    let view = limits.view(now);
    for key in ["instruments_per_connection", "instruments_per_message"] {
        let row = row_for(&view, key);
        assert_eq!(row.value, None, "{key}");
        assert_eq!(
            row.capability,
            Capability::Built,
            "{key} is built and waiting, not unbuilt"
        );
    }

    limits.set_universe(4_945, 100);
    let view = limits.view(now);
    assert_eq!(
        row_for(&view, "instruments_per_connection").value,
        Some(4_945)
    );
    assert_eq!(row_for(&view, "instruments_per_message").value, Some(100));

    limits.clear_universe();
    let view = limits.view(now);
    assert_eq!(row_for(&view, "instruments_per_connection").value, None);
    assert_eq!(row_for(&view, "instruments_per_message").value, None);
}

#[test]
fn a_batch_filled_to_the_cap_is_not_a_depleted_budget() {
    let now = noon_on("2026-09-21");
    let mut limits = Limits::default();
    limits.set_universe(4_945, INSTRUMENTS_PER_MESSAGE);

    let view = limits.view(now);
    let per_message = view
        .rows
        .iter()
        .find(|row| row.key == "instruments_per_message")
        .unwrap();

    assert_eq!(per_message.used.value, Some(INSTRUMENTS_PER_MESSAGE));
    assert!(
        exhausted(INSTRUMENTS_PER_MESSAGE, per_message.cap),
        "a batch at the cap satisfies the inclusive test every budget row uses"
    );
    assert!(
        !per_message.depletes,
        "batching to exactly 100 is the design, so the row must not render as a spent budget"
    );
    assert!(
        view.rows
            .iter()
            .filter(|row| row.key != "instruments_per_message")
            .all(|row| row.depletes),
        "every other cap is a budget that consumption uses up"
    );
}

#[test]
fn the_documented_dhan_caps_are_the_ones_the_docs_state() {
    assert_eq!(ORDERS_PER_SECOND, 10);
    assert_eq!(ORDERS_PER_DAY, 7_000);
    assert_eq!(DATA_PER_SECOND, 5);
    assert_eq!(DATA_PER_DAY, 100_000);
    assert_eq!(QUOTES_PER_SECOND, 1);
    assert_eq!(NON_TRADING_PER_SECOND, 20);
    assert_eq!(INSTRUMENTS_PER_CONNECTION, 5_000);
    assert_eq!(INSTRUMENTS_PER_MESSAGE, 100);
}

#[test]
fn telegrams_caps_sit_beside_the_brokers() {
    let view = Limits::default().view(0).with_telegram(Usage {
        in_last_minute: 7,
        longest_message: Some(812),
        failure: Some("Telegram returned HTTP 429: Too Many Requests".to_owned()),
    });
    let row = |key: &str| {
        view.rows
            .iter()
            .find(|row| row.key == key)
            .unwrap_or_else(|| panic!("{key} is listed"))
    };
    let minute = row("telegram_per_minute");
    assert_eq!((minute.used.value, minute.cap), (Some(7), 20));
    let longest = row("telegram_message_chars");
    assert_eq!((longest.used.value, longest.cap), (Some(812), 4094));
    assert!(view.telegram_failure.is_some());
}

#[test]
fn the_order_rows_read_what_the_executioner_sent() {
    let view = Limits::default().view(0).with_orders(412, 9, 3);
    let used = |key: &str| {
        view.rows
            .iter()
            .find(|row| row.key == key)
            .and_then(|row| row.used.value)
    };
    assert_eq!(used("orders_per_day"), Some(412));
    assert_eq!(used("orders_per_second"), Some(3));
    assert_eq!(view.orders_busiest_second, 9);
}

#[test]
fn a_per_second_row_resets_each_second_and_a_per_day_row_each_day() {
    let now = noon_on("2026-09-21");
    let mut limits = Limits::default();
    let orders = OrderSecond::default();
    for _ in 0..3 {
        limits.record_rest_call(now);
        orders.note(now);
    }
    limits.record_consent(now);
    let used = |view: &LimitsView, key: &str| {
        view.rows
            .iter()
            .find(|row| row.key == key)
            .and_then(|row| row.used.value)
    };

    let this_second = limits.view(now).with_orders(3, 3, orders.at(now));
    assert_eq!(used(&this_second, "non_trading_per_second"), Some(4));
    assert_eq!(used(&this_second, "orders_per_second"), Some(3));

    let next_second = limits.view(now + 1).with_orders(3, 3, orders.at(now + 1));
    assert_eq!(
        used(&next_second, "non_trading_per_second"),
        Some(0),
        "a per-second cap is judged against this second, not the day so far"
    );
    assert_eq!(used(&next_second, "orders_per_second"), Some(0));
    assert_eq!(
        used(&next_second, "consents"),
        Some(1),
        "a daily cap keeps counting"
    );
    assert_eq!(next_second.total_polls.value, Some(4));

    limits.record_rest_call(now + 1);
    assert_eq!(
        used(&limits.view(now + 1), "non_trading_per_second"),
        Some(1)
    );
    assert_eq!(used(&limits.view(now + 86_400), "consents"), Some(0));
}
