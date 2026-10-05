use super::*;

use crate::market::clock::{self, day_number_of};
use crate::metrics::Capability;

fn noon_on(date: &str) -> i64 {
    day_number_of(date).unwrap() * clock::SECONDS_PER_DAY - clock::IST_OFFSET_SECONDS + 12 * 3600
}

#[test]
fn a_consent_counts_against_the_consent_cap() {
    let now = noon_on("2026-09-21");
    let mut limits = Limits::default();
    limits.record_consent(now);
    limits.record_consent(now);

    assert_eq!(limits.consents(), 2);
    let view = limits.view(now);
    let consents = view.rows.iter().find(|row| row.key == "consents").unwrap();
    assert_eq!(consents.used.value, Some(2));
    assert_eq!(consents.cap, CONSENTS_PER_DAY);
    assert_eq!(consents.source, Source::Observed);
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
}

#[test]
fn the_view_reports_zero_for_a_stale_day_rather_than_yesterdays_count() {
    let monday = noon_on("2026-09-21");
    let tuesday = noon_on("2026-09-22");
    let mut limits = Limits::default();
    limits.record_consent(monday);

    let view = limits.view(tuesday);
    let consents = view.rows.iter().find(|row| row.key == "consents").unwrap();
    assert_eq!(consents.used.value, Some(0));
    assert_eq!(view.trading_day, "2026-09-22");
}

#[test]
fn exhausted_is_inclusive_so_the_cap_itself_blocks() {
    assert!(!exhausted(24, CONSENTS_PER_DAY));
    assert!(exhausted(25, CONSENTS_PER_DAY));
    assert!(exhausted(26, CONSENTS_PER_DAY));
}

fn granted(bucket: Bucket, category: crate::dhan::usage::Category) -> crate::dhan::usage::Usage {
    let mut usage = crate::dhan::usage::Usage::default();
    let at = Bucket::ALL.iter().position(|held| *held == bucket).unwrap();
    usage.categories[at] = category;
    usage
}

#[test]
fn every_rest_row_reads_what_the_pacer_granted() {
    let now = noon_on("2026-09-21");
    let bare = Limits::default().view(now);
    for key in [
        "data_per_second",
        "data_per_day",
        "quotes_per_second",
        "non_trading_per_second",
    ] {
        let row = bare.rows.iter().find(|row| row.key == key).unwrap();
        assert_eq!(
            row.used.value, None,
            "{key} is unknown until the pacer is read"
        );
    }

    let mut usage = granted(
        Bucket::NonTrading,
        crate::dhan::usage::Category {
            granted_this_second: 8,
            granted_today: 9_000,
            busiest_second: 16,
            throttled_today: 21,
            last_throttled_s: Some(now - 5),
        },
    );
    usage.categories[1].granted_this_second = 2;
    usage.categories[1].granted_today = 40;
    usage.categories[2].granted_this_second = 1;
    usage.categories[2].granted_today = 3_000;
    usage.order_polls_today = 7;
    let view = bare.with_api(usage, false);
    let used = |key: &str| {
        view.rows
            .iter()
            .find(|row| row.key == key)
            .and_then(|row| row.used.value)
    };
    assert_eq!(used("data_per_second"), Some(2));
    assert_eq!(used("data_per_day"), Some(40));
    assert_eq!(used("quotes_per_second"), Some(1));
    assert_eq!(
        used("non_trading_per_second"),
        Some(8),
        "Margin Sense's calls count here, not only the login and the morning's"
    );
    assert_eq!(view.order_polls.value, Some(7));
    assert_eq!(view.order_polls.capability, Capability::Built);
    assert_eq!(
        view.total_polls.value,
        Some(12_040),
        "every grant today, in every category"
    );
}

#[test]
fn a_configured_helper_shows_its_own_quote_and_non_trading_pools() {
    let now = noon_on("2026-10-05");
    let mut usage = granted(
        Bucket::HelperQuote,
        crate::dhan::usage::Category {
            granted_this_second: 1,
            granted_today: 183,
            busiest_second: 1,
            throttled_today: 0,
            last_throttled_s: None,
        },
    );
    let helper_non_trading = Bucket::ALL
        .iter()
        .position(|bucket| *bucket == Bucket::HelperNonTrading)
        .unwrap();
    usage.categories[helper_non_trading].granted_this_second = 6;
    let quote = Bucket::ALL
        .iter()
        .position(|bucket| *bucket == Bucket::Quote)
        .unwrap();
    usage.categories[quote].granted_this_second = 0;

    let alone = Limits::default().view(now).with_api(usage, false);
    assert!(
        alone.rows.iter().all(|row| !row.key.starts_with("helper_")),
        "with no helper account the table names one pool, unchanged"
    );

    let shared = Limits::default().view(now).with_api(usage, true);
    let keys: Vec<&str> = shared.rows.iter().map(|row| row.key).collect();
    let at = |key: &str| keys.iter().position(|held| *held == key).unwrap();
    assert_eq!(at("helper_quotes_per_second"), at("quotes_per_second") + 1);
    assert_eq!(
        at("helper_non_trading_per_second"),
        at("non_trading_per_second") + 1
    );
    let row = |key: &str| shared.rows.iter().find(|row| row.key == key).unwrap();
    assert_eq!(
        row("quotes_per_second").label,
        "quote API calls, trading account"
    );
    assert_eq!(row("quotes_per_second").used.value, Some(0));
    assert_eq!(
        row("helper_quotes_per_second").label,
        "quote API calls, helper account"
    );
    assert_eq!(
        row("helper_quotes_per_second").used.value,
        Some(1),
        "the helper's own window, which doubles the quote calls the engine can make"
    );
    assert_eq!(row("helper_quotes_per_second").cap, QUOTES_PER_SECOND);
    assert_eq!(row("helper_quotes_per_second").window, QUOTES_WINDOW);
    assert_eq!(row("helper_non_trading_per_second").used.value, Some(6));
    assert_eq!(
        row("helper_non_trading_per_second").cap,
        NON_TRADING_PER_SECOND
    );
}

#[test]
fn each_category_gives_its_grants_busiest_second_and_429s() {
    let now = noon_on("2026-09-21");
    let view = Limits::default().view(now).with_api(
        granted(
            Bucket::NonTrading,
            crate::dhan::usage::Category {
                granted_this_second: 8,
                granted_today: 9_000,
                busiest_second: 16,
                throttled_today: 21,
                last_throttled_s: Some(now - 5),
            },
        ),
        false,
    );
    assert_eq!(view.categories.len(), Bucket::ALL.len());
    let non_trading = view
        .categories
        .iter()
        .find(|row| row.category == Bucket::NonTrading.label())
        .unwrap();
    assert_eq!(non_trading.per_second, NON_TRADING_PER_SECOND);
    assert_eq!(non_trading.granted_today, 9_000);
    assert_eq!(non_trading.busiest_second, 16);
    assert_eq!(non_trading.throttled_today, 21);
    assert_eq!(non_trading.last_throttled_at_ms, Some((now - 5) * 1_000));
    assert!(non_trading.pauses);
    let order = view
        .categories
        .iter()
        .find(|row| row.category == Bucket::Order.label())
        .unwrap();
    assert_eq!(
        (order.throttled_today, order.last_throttled_at_ms),
        (0, None)
    );
    assert!(!order.pauses);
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
    assert_eq!(used(&this_second, "orders_per_second"), Some(3));

    let next_second = limits.view(now + 1).with_orders(3, 3, orders.at(now + 1));
    assert_eq!(
        used(&next_second, "orders_per_second"),
        Some(0),
        "a per-second cap is judged against this second, not the day so far"
    );
    assert_eq!(
        used(&next_second, "consents"),
        Some(1),
        "a daily cap keeps counting"
    );
    assert_eq!(used(&limits.view(now + 86_400), "consents"), Some(0));
}
