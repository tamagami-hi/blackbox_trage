use super::*;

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
