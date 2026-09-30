use super::*;

fn frame_at(at_ms: i64) -> DepthFrame {
    DepthFrame {
        bytes: 1_332,
        packets: 2,
        gap_us: None,
        decode_us: 9,
        at_ms,
    }
}

#[test]
fn a_recovery_runs_from_the_loss_to_the_first_frame_on_the_new_connection() {
    let slot = DepthSlot::default();
    slot.lost(1_790_000_001_000);
    slot.lost(1_790_000_003_000);
    slot.connected(180_000, 1_790_000_005_000, true);
    assert_eq!(
        slot.recovery(),
        None,
        "connected is not recovered: no book has moved yet"
    );

    slot.frame(&frame_at(1_790_000_005_400));
    assert_eq!(
        slot.recovery(),
        Some((1_790_000_005_400, 4_400)),
        "from the first loss, not the failed retry after it, to the first frame"
    );
    slot.frame(&frame_at(1_790_000_006_000));
    assert_eq!(
        slot.recovery(),
        Some((1_790_000_005_400, 4_400)),
        "only the first frame after a loss is the recovery"
    );
}

#[test]
fn a_socket_back_with_nothing_to_carry_or_no_longer_wanted_has_nothing_to_recover() {
    let empty = DepthSlot::default();
    empty.lost(1_790_000_001_000);
    empty.connected(150_000, 1_790_000_002_000, false);
    empty.frame(&frame_at(1_790_000_090_000));
    assert_eq!(
        empty.recovery(),
        None,
        "a base socket reopened empty recovered at its connect; its first contract minutes later \
         must not read as a recovery of minutes"
    );

    let released = DepthSlot::default();
    released.lost(1_790_000_001_000);
    released.idle();
    released.connected(150_000, 1_790_000_080_000, true);
    released.frame(&frame_at(1_790_000_080_100));
    assert_eq!(released.recovery(), None);
}

#[test]
fn a_frame_is_counted_on_its_own_socket_and_heard_is_the_later_of_frame_and_connect() {
    let cells = DepthCells::default();
    let slot = cells.slot(1).expect("a second socket");
    assert_eq!(slot.heard_at_ms(), None);
    slot.connected(120_000, 1_790_000_000_000, true);
    assert_eq!(slot.heard_at_ms(), Some(1_790_000_000_000));
    slot.frame(&frame_at(1_790_000_000_700));

    assert_eq!(slot.heard_at_ms(), Some(1_790_000_000_700));
    assert_eq!(slot.last_frame_at_ms(), Some(1_790_000_000_700));
    assert_eq!((cells.frames(), cells.bytes()), (1, 1_332));
    assert_eq!(cells.slot(0).map(DepthSlot::frames), Some(0));
    assert_eq!(
        slot.updates_last_second(1_790_000_001),
        2,
        "a bid and an ask packet are two updates"
    );
}
