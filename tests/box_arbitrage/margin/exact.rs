use super::*;
use crate::box_arbitrage::execution::orders::Command;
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
fn an_unmeasured_exact_figure_leaves_the_cached_reservation_standing() {
    let placed = admitted(40_000);
    let cached = placed.margin.amount;
    let Command::Enter(entry) = settle(placed, &Exact::Unmeasured("timed out".to_owned())) else {
        panic!("the cached figure was reserved at the signal and still stands");
    };
    assert_eq!(entry.margin.amount, cached);
    assert_eq!(entry.margin.basis, MarginBasis::Estimated);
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
