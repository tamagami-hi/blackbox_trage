use super::*;

const HEADER: &str = "EXCH_ID,SEGMENT,SECURITY_ID,INSTRUMENT,UNDERLYING_SYMBOL,SYMBOL_NAME,SM_EXPIRY_DATE,STRIKE_PRICE,OPTION_TYPE,LOT_SIZE";

#[test]
fn an_index_future_is_never_parsed_as_a_spot_instrument() {
    let text = format!(
        "{HEADER}\n\
         NSE,D,35938,FUTIDX,NIFTYFPI,NIFTYFPI-Sep2026-FUT,2026-09-29,0,,65\n\
         NSE,D,65461,OPTIDX,NIFTYFPI,NIFTYFPI-Sep2026-24000-CE,2026-09-29,24000.000000,CE,65\n\
         NSE,I,13,INDEX,NIFTY,NIFTY,0001-01-01,0,,0\n"
    );

    let master = parse_instrument_master(&text).unwrap();

    assert_eq!(
        master.spots.len(),
        1,
        "only the INDEX row may become a spot instrument"
    );
    assert_eq!(master.spots[0].security_id, "13");
    assert_eq!(master.spots[0].kind, SpotKind::Index);
    assert!(
        !master.spots.iter().any(|row| row.security_id == "35938"),
        "a futures row carries basis and must never stand in for spot"
    );
    assert_eq!(master.report.option_rows, 1);
    assert_eq!(master.report.spot_rows, 1);
}
