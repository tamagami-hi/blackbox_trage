use super::*;

use std::sync::Arc;

use crate::box_arbitrage::watcher::monitor::{MarkBook, Priced};

fn priced(net_rupees: i64) -> Mark {
    Mark::Priced(Priced {
        net_pnl: Money::from_rupees(net_rupees),
        realisable_net: Money::from_rupees(net_rupees - 50),
        floor_net: Money::from_rupees(net_rupees - 50),
        remaining_edge: Money::from_rupees(200),
        closing_credit: Money::from_rupees(49_600),
        exit_charge_estimate: Money::from_rupees(235),
        profit_target: Money::from_rupees(900),
        convergence_threshold: Money::from_rupees(320),
        minimum_exit_net: Money::from_rupees(100),
    })
}

fn mark(intent: &str, mode: Mode, mark: Mark) -> BoxMark {
    BoxMark {
        intent: Arc::from(intent),
        mode,
        opened_at_ms: 1_790_000_000_000,
        book_age_us: Some(3_400_000),
        book: MarkBook::Depth20,
        mark,
    }
}

#[test]
fn a_priced_mark_carries_its_gap_to_the_target_and_the_book_it_was_priced_on() {
    let view = MarksView::of(
        &[mark("2026-09-28-000001", Mode::Paper, priced(1_000))],
        1_790_000_060_000,
    );

    assert_eq!(view.priced, 1);
    assert_eq!(view.unpriced, 0);
    let row = &view.rows[0];
    assert_eq!(row.mode, "paper");
    assert_eq!(row.net_pnl.as_deref(), Some("1000.00"));
    assert_eq!(row.realisable_net.as_deref(), Some("950.00"));
    assert_eq!(
        row.gap_to_target.as_deref(),
        Some("-50.00"),
        "the floor already clears the target by fifty rupees"
    );
    assert_eq!(row.held_ms, 60_000);
    assert_eq!(row.book_age_ms, Some(3_400));
    assert_eq!(row.book, "20-level depth");
    assert_eq!(row.unpriced_reason, None);
}

#[test]
fn an_unpriced_mark_names_its_reason_and_carries_no_figure() {
    let view = MarksView::of(
        &[mark(
            "2026-09-28-000002",
            Mode::Live,
            Mark::Unpriced("a leg's book is not live on this pass"),
        )],
        1_790_000_060_000,
    );

    let row = &view.rows[0];
    assert_eq!(
        row.unpriced_reason,
        Some("a leg's book is not live on this pass")
    );
    assert_eq!(
        (row.net_pnl.as_deref(), row.realisable_net.as_deref()),
        (None, None),
        "an unpriced box shows nothing, never a zero"
    );
    assert_eq!(view.unpriced, 1);
}

#[test]
fn the_unrealised_sum_is_per_mode_and_never_mixes_them() {
    let view = MarksView::of(
        &[
            mark("2026-09-28-000001", Mode::Paper, priced(1_000)),
            mark("2026-09-28-000002", Mode::Paper, priced(250)),
            mark("2026-09-28-000003", Mode::Live, priced(400)),
        ],
        1_790_000_060_000,
    );

    assert_eq!(view.unrealised.paper.as_deref(), Some("1250.00"));
    assert_eq!(
        view.unrealised.live.as_deref(),
        Some("400.00"),
        "live carries only the live box"
    );
}

#[test]
fn one_unpriced_box_withholds_only_its_own_mode_sum() {
    let view = MarksView::of(
        &[
            mark("2026-09-28-000001", Mode::Paper, priced(1_000)),
            mark("2026-09-28-000002", Mode::Paper, Mark::Unpriced("stale")),
            mark("2026-09-28-000003", Mode::Live, priced(400)),
        ],
        1_790_000_060_000,
    );

    assert_eq!(
        view.unrealised.paper, None,
        "a partial sum would read as the day's whole unrealised position"
    );
    assert_eq!(view.unrealised.live.as_deref(), Some("400.00"));
}

#[test]
fn no_open_box_in_a_mode_is_nothing_unrealised() {
    let view = MarksView::of(&[], 1_790_000_060_000);
    assert_eq!(view.unrealised.paper.as_deref(), Some("0.00"));
    assert_eq!(view.unrealised.live.as_deref(), Some("0.00"));
    assert!(view.rows.is_empty());
}
