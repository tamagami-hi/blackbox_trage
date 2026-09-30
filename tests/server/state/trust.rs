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
