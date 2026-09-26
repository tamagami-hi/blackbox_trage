use super::*;
use crate::box_arbitrage::execution::orders::ResidualBox;
use crate::box_arbitrage::strategy::box_math::{BOX_LEGS, ClosingLeg, ExitReason};
use crate::box_arbitrage::watcher::monitor::ExitSignal;
use crate::box_arbitrage::watcher::support::{Ladder, idle_dispatch, snapshot_with};
use crate::common::depth::Side;
use crate::common::money::{Money, Price};
use crate::control::profiles::OrderType;
use crate::dhan::feed_packets::DepthSide;

#[test]
fn an_unwind_builds_when_a_leg_with_nothing_to_offset_has_no_quote() {
    let mut snapshot = snapshot_with(2, 10, &|_| Ladder {
        call_bid: 100,
        call_ask: 101,
        put_bid: 100,
        put_ask: 101,
    });
    let legs_at = [0, 2, 3, 1];
    for level in &mut snapshot.contracts[0].depth {
        level.bid = DepthSide::default();
    }
    let residual = ResidualBox {
        intent: Arc::from("0000-00-00-000001"),
        security_ids: legs_at.map(|at| snapshot.contracts[at].security_id),
        opened_sides: [Side::Buy, Side::Sell, Side::Buy, Side::Sell],
        residual_units: [0, 30, 0, 0],
        requested: false,
    };

    let order = idle_dispatch()
        .unwind(&snapshot, &residual, legs_at)
        .expect("a leg with nothing to offset must not need a quote to sell into");

    assert_eq!(order.legs[1].quantity_units, 30);
    assert_eq!(order.legs[1].side, Side::Buy);
}

fn exit_signal(reason: ExitReason, stock_option: bool) -> ExitSignal {
    ExitSignal {
        intent: Arc::from("0000-00-00-000002"),
        reason,
        forced: false,
        net_pnl: Money::from_rupees(100),
        realisable_net: Money::from_rupees(100),
        remaining_edge: Money::ZERO,
        closing_credit: Money::from_rupees(1_000),
        exit_charge_estimate: Money::from_rupees(20),
        closing: std::array::from_fn(|at| ClosingLeg {
            side: if at % 2 == 0 { Side::Sell } else { Side::Buy },
            turnover: Money::from_rupees(500),
            limit_price: Price::from_units(10_000_000).expect("a price"),
            charges: Money::from_rupees(5),
        }),
        quotes: [crate::dhan::feed_packets::Depth::default(); BOX_LEGS],
        security_ids: [1, 2, 3, 4],
        tick_units: [5_000; BOX_LEGS],
        stock_option,
        basis: crate::box_arbitrage::strategy::fixtures::exit_basis(),
    }
}

#[test]
fn an_exit_takes_the_configured_limit_and_only_an_index_drain_goes_to_market() {
    let mut dispatch = idle_dispatch();
    dispatch.execution.order_type = OrderType::AggressiveLimit;
    dispatch.execution.aggressive_limit_ticks = 2;

    let converged = dispatch.exit(&exit_signal(ExitReason::EdgeConverged, false));
    assert_eq!(converged.order_type, OrderType::AggressiveLimit);
    assert_eq!(
        converged.closing[0].limit_price.units(),
        10_000_000 - 10_000
    );
    assert_eq!(
        converged.closing[1].limit_price.units(),
        10_000_000 + 10_000
    );

    let index_drain = dispatch.exit(&exit_signal(ExitReason::Drain, false));
    assert_eq!(index_drain.order_type, OrderType::Market);
    assert_eq!(index_drain.closing[1].limit_price.units(), 10_000_000);

    let stock_drain = dispatch.exit(&exit_signal(ExitReason::Drain, true));
    assert_eq!(
        stock_drain.order_type,
        OrderType::AggressiveLimit,
        "a stock option is never drained with a market order"
    );
    assert_eq!(
        stock_drain.closing[1].limit_price.units(),
        10_000_000 + 10_000
    );
}
