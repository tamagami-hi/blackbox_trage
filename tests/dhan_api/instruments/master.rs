use super::*;

const HEADER: &str = "EXCH_ID,SEGMENT,SECURITY_ID,INSTRUMENT,UNDERLYING_SYMBOL,SYMBOL_NAME,SM_EXPIRY_DATE,STRIKE_PRICE,OPTION_TYPE,LOT_SIZE,TICK_SIZE,SM_FREEZE_QTY";

#[test]
fn an_index_future_is_never_parsed_as_a_spot_instrument() {
    let text = format!(
        "{HEADER}\n\
         NSE,D,35938,FUTIDX,NIFTYFPI,NIFTYFPI-Sep2026-FUT,2026-09-29,0,,65,5.0000,100000\n\
         NSE,D,65461,OPTIDX,NIFTYFPI,NIFTYFPI-Sep2026-24000-CE,2026-09-29,24000.000000,CE,65,5.0000,100000\n\
         NSE,I,13,INDEX,NIFTY,NIFTY,0001-01-01,0,,0,5.0000,100000\n"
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

#[test]
fn a_contract_without_a_usable_lot_size_is_dropped_rather_than_sized_at_zero() {
    let text = format!(
        "{HEADER}\n\
         NSE,D,65461,OPTIDX,NIFTY,NIFTY-24000-CE,2026-09-29,24000.000000,CE,0,5.0000,100000\n\
         NSE,D,65462,OPTIDX,NIFTY,NIFTY-24000-PE,2026-09-29,24000.000000,PE,65,5.0000,100000\n"
    );

    let master = parse_instrument_master(&text).unwrap();

    assert_eq!(master.report.skipped_bad_lot_size, 1);
    assert_eq!(
        master.options.len(),
        1,
        "a zero lot size sizes every box at nothing, so the contract cannot be kept"
    );
    assert_eq!(master.options[0].lot_size, 65);
    assert_eq!(master.options[0].freeze_quantity, 100_000);
}

#[test]
fn a_tick_size_in_paise_becomes_price_units_and_an_absent_one_drops_the_contract() {
    let text = format!(
        "{HEADER}\n\
         NSE,D,65461,OPTIDX,NIFTY,NIFTY-24000-CE,2026-09-29,24000.000000,CE,65,5.0000,100000\n\
         NSE,D,65462,OPTIDX,NIFTY,NIFTY-24100-CE,2026-09-29,24100.000000,CE,65,,100000\n"
    );

    let master = parse_instrument_master(&text).unwrap();

    assert_eq!(master.options.len(), 1);
    assert_eq!(
        master.options[0].tick_size_units, 5_000,
        "five paise is five thousand price units at the hundred-thousand scale"
    );
    assert_eq!(master.report.skipped_bad_tick_size, 1);
}

#[test]
fn a_security_id_is_one_canonical_positive_integer_everywhere_it_is_read() {
    assert_eq!(security_id_of("52175"), Some(52_175));
    for refused in ["", "0", "-5", "007", " 52175", "52175.0", "2147483648"] {
        assert_eq!(
            security_id_of(refused),
            None,
            "{refused:?} would be polled under one id and routed under another"
        );
    }
}
