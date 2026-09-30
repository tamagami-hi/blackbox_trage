use super::*;

#[test]
fn a_lead_keeps_its_sign_through_the_percentiles() {
    let ring = LeadRing::default();
    assert_eq!(
        ring.lead(),
        Lead::default(),
        "nothing measured is no figure, not zero"
    );
    for lead in [-4_000, -1_000, 2_000, 3_000, 9_000] {
        ring.record(lead);
    }
    assert_eq!(
        ring.lead(),
        Lead {
            p50: Some(2_000),
            p90: Some(9_000),
            samples: 5
        }
    );
}
