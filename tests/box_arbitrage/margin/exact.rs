use super::*;
use crate::box_arbitrage::execution::orders::{Because, Command};
use crate::box_arbitrage::execution::synthetic::entry_book;
use crate::box_arbitrage::execution::walkthrough::order;

fn admitted(headroom_rupees: i64) -> EntryOrder {
    let mut placed = order(&entry_book()).expect("the fixture prices");
    placed.margin.headroom = Some(Money::from_rupees(headroom_rupees));
    placed.budgets.entry_gate = placed.proposal.expected_net;
    placed
}

#[test]
fn an_exact_figure_within_the_headroom_replaces_the_cached_reservation() {
    let placed = admitted(50_000);
    let cached = placed.margin.cached;

    let Command::Enter(entry) = settle(placed, &Exact::Measured(Money::from_rupees(41_250))) else {
        panic!("an affordable exact figure lets the box through");
    };
    assert_eq!(entry.margin.amount, Money::from_rupees(41_250));
    assert_eq!(entry.margin.basis, MarginBasis::Exact);
    assert_eq!(
        entry.margin.cached, cached,
        "the cached figure is kept beside it"
    );
}

#[test]
fn an_exact_figure_over_the_headroom_aborts_the_box_before_the_executioner() {
    let Command::MarginRefused(refusal) = settle(
        admitted(40_000),
        &Exact::Measured(Money::from_rupees(41_250)),
    ) else {
        panic!("an unaffordable exact figure must not reach the executioner as an entry");
    };
    assert_eq!(refusal.exact, Money::from_rupees(41_250));
    assert_eq!(refusal.headroom, Money::from_rupees(40_000));
}

#[test]
fn a_throttled_measure_holds_the_entry_until_the_pause_ends_rather_than_sending_it() {
    let before = crate::server::state::now_millis();
    let command = settle(admitted(40_000), &Exact::Throttled("HTTP 429".to_owned()));
    let after = crate::server::state::now_millis();

    let Command::QuoteRefused(refusal) = command else {
        panic!("row 49: an entry whose exact margin was not measured is held back, never sent");
    };
    assert_eq!(refusal.because, Because::MarginUnmeasured);
    let until_ms = refusal.refutation.until_ms.expect("the hold has an expiry");
    let pause = crate::dhan::pacing::pause().as_millis() as i64;
    assert!(
        until_ms >= before + pause && until_ms <= after + pause,
        "a 429 holds the box exactly as long as the pacer's pause: {until_ms} against \
         {before}..{after} plus {pause}"
    );
    assert!(
        refusal.detail.contains("held back for 5s") && refusal.detail.contains("HTTP 429"),
        "the note must say why it was held and for how long: {}",
        refusal.detail
    );
}

#[test]
fn a_failed_measure_holds_the_entry_for_a_minute_rather_than_sending_it_on_the_estimate() {
    for detail in ["timed out", "no Dhan session is cached"] {
        let before = crate::server::state::now_millis();
        let command = settle(admitted(40_000), &Exact::Unmeasured(detail.to_owned()));
        let after = crate::server::state::now_millis();

        let Command::QuoteRefused(refusal) = command else {
            panic!("row 49: {detail} must hold the box, not send it on Margin Sense's estimate");
        };
        assert_eq!(refusal.because, Because::MarginUnmeasured);
        let until_ms = refusal.refutation.until_ms.expect("the hold has an expiry");
        assert!(
            until_ms >= before + FAILED_RETRY_MS && until_ms <= after + FAILED_RETRY_MS,
            "the wait matches Margin Sense's own after a failed call: {until_ms} against \
             {before}..{after} plus {FAILED_RETRY_MS}"
        );
        assert!(
            refusal.detail.contains("held back for 60s") && refusal.detail.contains(detail),
            "the note must carry Dhan's own reason: {}",
            refusal.detail
        );
    }
}

#[test]
fn the_exact_request_names_the_whole_box_at_its_own_quantity_and_limits() {
    let placed = admitted(50_000);
    let key = key_of(&placed);
    assert_eq!(key.contract_ids, placed.proposal.identity.security_ids);
    assert_eq!(key.quantity, placed.proposal.quantity.units());
    assert_eq!(
        key.limit_units,
        std::array::from_fn(|at| placed.proposal.legs[at].limit.units())
    );
}

#[test]
fn a_throttled_quote_holds_the_box_for_the_pause_the_pacer_will_serve() {
    let before = crate::server::state::now_millis();
    let Books::Held { detail, until_ms } = held_books("HTTP 429".to_owned()) else {
        panic!("a throttled quote is held, not merely unquoted");
    };
    let after = crate::server::state::now_millis();
    let pause = crate::dhan::pacing::pause().as_millis() as i64;

    assert_eq!(detail, "HTTP 429");
    assert!(
        until_ms >= before + pause && until_ms <= after + pause,
        "the hold must last as long as the pacer's pause: {until_ms} against {before}..{after} \
         plus {pause}"
    );
}

#[tokio::test(start_paused = true)]
async fn a_paused_margin_category_gives_the_measure_up_rather_than_waiting_it_out() {
    let pacer = crate::dhan::fixtures::idle();
    let bucket = Bucket::of_margin_calculator();
    pacer.note_throttled(bucket).await;
    let called = std::sync::atomic::AtomicBool::new(false);

    let asked = tokio::time::Instant::now();
    let measured = measured_within(&pacer, bucket, async {
        called.store(true, std::sync::atomic::Ordering::SeqCst);
        Ok(Money::from_rupees(41_250))
    })
    .await;
    let waited = tokio::time::Instant::now().duration_since(asked);

    let Exact::Throttled(detail) = measured else {
        panic!(
            "a pause the wait outlasts reads as throttled, not as a plain failure: {measured:?}"
        );
    };
    assert!(
        detail.contains("within 2s"),
        "the detail must say the permit never came: {detail}"
    );
    assert!(
        waited >= Duration::from_secs(2) && waited < crate::dhan::pacing::pause(),
        "the measure waited {waited:?}; the bound is 2s and the pause is {:?}, so a broker update \
         batched behind it must not wait the pause out",
        crate::dhan::pacing::pause()
    );
    assert!(
        !called.load(std::sync::atomic::Ordering::SeqCst),
        "the margin call must not be made without a permit"
    );
}

#[tokio::test(start_paused = true)]
async fn a_permit_that_comes_in_time_lets_the_margin_call_through() {
    let pacer = crate::dhan::fixtures::idle();
    let called = std::sync::atomic::AtomicBool::new(false);

    let measured = measured_within(&pacer, Bucket::of_margin_calculator(), async {
        called.store(true, std::sync::atomic::Ordering::SeqCst);
        Ok(Money::from_rupees(41_250))
    })
    .await;

    assert_eq!(measured, Exact::Measured(Money::from_rupees(41_250)));
    assert!(
        called.load(std::sync::atomic::Ordering::SeqCst),
        "an unpaused category grants at once and the call is made"
    );
}

#[test]
fn a_quote_that_got_no_answer_is_unquoted_and_only_an_answer_that_refused_is_refused() {
    assert!(matches!(books_of(Ok(Quotes::default())), Books::Read(_)));
    assert_eq!(
        books_of(Err(Unread::NoAnswer("timed out".to_owned()))),
        Books::Unquoted("timed out".to_owned()),
        "a timeout, a connection error or a body cut off mid-read is no answer, so the spots \
         riding with it did not cause it"
    );
    assert_eq!(
        books_of(Err(Unread::Refused("HTTP 400".to_owned()))),
        Books::Refused("HTTP 400".to_owned())
    );
    assert_eq!(
        books_of(Err(Unread::Denied("HTTP 401".to_owned()))),
        Books::Refused("HTTP 401".to_owned()),
        "an account Dhan will not serve refuses the call like any other answer"
    );
    assert!(
        matches!(
            books_of(Err(Unread::Throttled("HTTP 429".to_owned()))),
            Books::Held { .. }
        ),
        "a 429 holds for the pause, as before"
    );
}
