use super::*;

const RUPEE: i64 = 100_000;

fn reply(rows: &str) -> Vec<u8> {
    format!(r#"{{"status":"success","data":{{"NSE_FNO":{{{rows}}}}}}}"#).into_bytes()
}

const CIPLA_1400_CE: &str = r#""96649":{"last_price":11.45,"depth":{
    "buy":[{"quantity":850,"orders":1,"price":11.4},{"quantity":425,"orders":1,"price":11.35},
           {"quantity":0,"orders":0,"price":0}],
    "sell":[{"quantity":425,"orders":1,"price":11.5},{"quantity":850,"orders":2,"price":11.6}]}}"#;

#[test]
fn a_quote_reads_into_the_same_five_levels_the_feed_fills() {
    let books = parse(&reply(CIPLA_1400_CE), ExchangeSegment::NseFno, &[96_649])
        .expect("a well formed quote");
    let book = books[&96_649];

    assert_eq!(book[0].bid.price_units, Some(1_140 * RUPEE / 100));
    assert_eq!(book[0].bid.quantity, 850);
    assert_eq!(book[1].bid.price_units, Some(1_135 * RUPEE / 100));
    assert_eq!(book[0].ask.price_units, Some(1_150 * RUPEE / 100));
    assert_eq!(book[1].ask.orders, 2);
    assert!(
        !book[2].bid.is_available(),
        "a zero level is empty, not a bid at zero"
    );
    assert!(!book[4].ask.is_available());
}

#[test]
fn a_leg_dhan_left_out_is_absent_rather_than_failing_the_whole_call() {
    let books = parse(
        &reply(CIPLA_1400_CE),
        ExchangeSegment::NseFno,
        &[96_649, 63_214],
    )
    .expect("one missing book must not refuse the contracts Dhan did quote");
    assert!(books.contains_key(&96_649));
    assert!(
        !books.contains_key(&63_214),
        "the book Dhan left out is absent, so only the commands needing it are refused"
    );
}

#[test]
fn a_reply_for_a_thousand_contracts_fits_the_size_limit_with_room() {
    let bytes = CIPLA_1400_CE.len();
    let thousand = bytes * MAX_CONTRACTS_PER_QUOTE;
    assert!(
        thousand < 2 * 1024 * 1024,
        "a thousand contracts at {bytes} bytes each is {thousand}, which must fit the cap"
    );
    let too_many: Vec<i32> = (0..=MAX_CONTRACTS_PER_QUOTE as i32).collect();
    assert_eq!(too_many.len(), MAX_CONTRACTS_PER_QUOTE + 1);
}

#[test]
fn a_quote_that_is_not_a_success_is_an_error() {
    let failed = br#"{"status":"failure","remarks":"rate limited"}"#;
    assert!(parse(failed, ExchangeSegment::NseFno, &[96_649]).is_err());
}

#[test]
fn a_book_out_of_price_order_is_left_out_rather_than_walked() {
    let crossed = r#""96649":{"depth":{
        "buy":[{"quantity":850,"orders":1,"price":11.3},{"quantity":425,"orders":1,"price":11.35}],
        "sell":[]}}"#;
    let books = parse(&reply(crossed), ExchangeSegment::NseFno, &[96_649])
        .expect("the envelope itself is sound");
    assert!(
        books.is_empty(),
        "bids must fall level by level, so a crossed book is never handed to the walker"
    );
}
