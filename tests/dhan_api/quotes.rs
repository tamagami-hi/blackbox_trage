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
fn a_quote_missing_a_leg_is_an_error_naming_it() {
    let refused = parse(
        &reply(CIPLA_1400_CE),
        ExchangeSegment::NseFno,
        &[96_649, 63_214],
    )
    .expect_err("the second leg was not quoted");
    assert!(refused.contains("63214"), "{refused}");
}

#[test]
fn a_quote_that_is_not_a_success_is_an_error() {
    let failed = br#"{"status":"failure","remarks":"rate limited"}"#;
    assert!(parse(failed, ExchangeSegment::NseFno, &[96_649]).is_err());
}

#[test]
fn a_book_out_of_price_order_is_refused_rather_than_walked() {
    let crossed = r#""96649":{"depth":{
        "buy":[{"quantity":850,"orders":1,"price":11.3},{"quantity":425,"orders":1,"price":11.35}],
        "sell":[]}}"#;
    let refused = parse(&reply(crossed), ExchangeSegment::NseFno, &[96_649])
        .expect_err("bids must fall level by level");
    assert!(refused.contains("order"), "{refused}");
}
