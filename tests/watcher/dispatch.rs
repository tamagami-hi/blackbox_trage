use super::*;
use crate::dhan_api::feed_packets::DepthSide;
use crate::execution::orders::ResidualBox;
use crate::strategy::depth::Side;
use crate::watcher::support::{Ladder, idle_dispatch, snapshot_with};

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
