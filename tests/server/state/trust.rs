use super::*;

#[test]
fn the_counts_add_up_across_frames_and_the_rates_are_the_second_that_finished() {
    let cells = TouchCells::default();
    let tally = TouchTally {
        depth_updates: 30,
        main_updates: 20,
        depth_touches: 6,
        main_touches: 5,
        matched: 4,
        missed_by_depth: 1,
        missed_by_main: 0,
        leads_us: vec![1_500, -500],
    };
    cells.counted(&tally, 1_790_000_000);
    cells.counted(&tally, 1_790_000_000);

    let view = cells.view(1_790_000_001, 7);
    assert_eq!(view.compared, 7);
    assert_eq!(
        (
            view.depth_updates_last_second,
            view.main_updates_last_second
        ),
        (60, 40)
    );
    assert_eq!(
        (view.depth_touches, view.main_touches, view.matched),
        (12, 10, 8)
    );
    assert_eq!((view.missed_by_depth, view.missed_by_main), (2, 0));
    assert_eq!(view.lead_us.samples, 4);
    assert_eq!(view.lead_us.p50, Some(-500));
}

#[test]
fn the_gaps_add_up_across_calls_as_a_median_and_ninetieth_and_prices_show_as_text() {
    use crate::box_arbitrage::margin::agreement::{Agreement, Disagreement};
    use crate::common::money::{Money, format_inr};

    let cells = AgreementCells::default();
    assert_eq!(
        cells.view().touch_gap.samples,
        0,
        "before any quote call covers a 20-level book there is no gap to show"
    );
    cells.counted(&Agreement {
        compared: 2,
        touch_gaps: vec![0, 0, 5_000, 100_000],
        deep_ages_us: vec![2_000, 8_000],
        net_gaps: vec![-250_000],
        both_passed: 1,
        ..Agreement::default()
    });
    cells.counted(&Agreement {
        compared: 1,
        touch_gaps: vec![0, 0],
        deep_passed_quote_refused: 1,
        last_disagreement: Some(Disagreement {
            security_id: 51382,
            quote: [Some(10_025_000), Some(10_030_000)],
            deep: [Some(10_020_000), None],
            at_ms: 1_790_000_000_000,
        }),
        ..Agreement::default()
    });

    let view = cells.view();
    assert_eq!(view.compared, 3);
    assert_eq!(view.touch_gap.samples, 6);
    assert_eq!(view.touch_gap.p50.as_deref(), Some("₹0.00"));
    assert_eq!(view.touch_gap.p90.as_deref(), Some("₹1.00"));
    assert_eq!(
        view.net_gap.p50,
        Some(format_inr(Money::from_units(-250_000))),
        "a 20-level net under the quote's is shown negative"
    );
    assert_eq!(
        (view.deep_age_ms.p50, view.deep_age_ms.p90),
        (Some(2), Some(8))
    );
    assert_eq!((view.both_passed, view.deep_passed_quote_refused), (1, 1));
    let last = view
        .last_disagreement
        .expect("the last disagreement is shown");
    assert_eq!(last.security_id, 51382);
    assert_eq!(last.quote_bid.as_deref(), Some("100.25"));
    assert_eq!(last.deep_bid.as_deref(), Some("100.20"));
    assert_eq!(last.deep_ask, None, "an empty side stays empty, never zero");
}

#[test]
fn the_margin_gap_reads_as_signed_percentages() {
    let ring = crate::metrics::leads::LeadRing::default();
    assert_eq!(percent_gap(&ring).samples, 0);
    for basis_points in [-50, 2_000, 8_800] {
        ring.record(basis_points);
    }
    let gap = percent_gap(&ring);
    assert_eq!(gap.p50.as_deref(), Some("+20.00%"));
    assert_eq!(gap.p90.as_deref(), Some("+88.00%"));
    ring.record(-50);
    ring.record(-50);
    assert_eq!(
        percent_gap(&ring).p50.as_deref(),
        Some("-0.50%"),
        "under one percent below still reads negative"
    );
}
