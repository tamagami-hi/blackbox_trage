use super::*;

const DOCUMENTED: [(u8, ExchangeSegment); 6] = [
    (0, ExchangeSegment::IdxI),
    (1, ExchangeSegment::NseEq),
    (2, ExchangeSegment::NseFno),
    (4, ExchangeSegment::BseEq),
    (5, ExchangeSegment::McxComm),
    (8, ExchangeSegment::BseFno),
];

#[test]
fn every_documented_wire_code_resolves_to_its_segment() {
    for (code, segment) in DOCUMENTED {
        assert_eq!(
            ExchangeSegment::from_code(code),
            Some(segment),
            "code {code} must be {}",
            segment.as_str()
        );
    }
}

#[test]
fn an_unassigned_code_resolves_to_nothing_rather_than_the_next_segment() {
    assert_eq!(
        ExchangeSegment::from_code(6),
        None,
        "6 is unassigned, so the table is a lookup and not an ordinal"
    );
    for code in [3, 7, 9, 200, u8::MAX] {
        assert_eq!(
            ExchangeSegment::from_code(code),
            None,
            "code {code} is not a segment this engine subscribes"
        );
    }
}
