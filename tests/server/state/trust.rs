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
fn the_quote_agreement_adds_up_across_calls_and_shows_its_share_and_prices_as_text() {
    use crate::box_arbitrage::margin::agreement::{Agreement, Disagreement};

    let cells = AgreementCells::default();
    assert!(
        cells.view().touch_agreed_percent.is_none(),
        "before any quote call covers a 20-level book there is no share to show"
    );
    cells.counted(&Agreement {
        compared: 2,
        touch_agreed: 2,
        five_agreed: 1,
        both_passed: 1,
        ..Agreement::default()
    });
    cells.counted(&Agreement {
        compared: 1,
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
    assert_eq!(
        (view.compared, view.touch_agreed, view.five_agreed),
        (3, 2, 1)
    );
    assert_eq!(view.touch_agreed_percent.as_deref(), Some("66.7"));
    assert_eq!((view.both_passed, view.deep_passed_quote_refused), (1, 1));
    let last = view
        .last_disagreement
        .expect("the last disagreement is shown");
    assert_eq!(last.security_id, 51382);
    assert_eq!(last.quote_bid.as_deref(), Some("100.25"));
    assert_eq!(last.deep_bid.as_deref(), Some("100.20"));
    assert_eq!(last.deep_ask, None, "an empty side stays empty, never zero");
}
