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
    let books = parse(&reply(CIPLA_1400_CE), &[96_649], &[]).expect("a well formed quote");
    let book = books.read[&96_649];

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
    let books = parse(&reply(CIPLA_1400_CE), &[96_649, 63_214], &[])
        .expect("one missing book must not refuse the contracts Dhan did quote");
    assert!(books.read.contains_key(&96_649));
    assert!(
        !books.read.contains_key(&63_214),
        "the book Dhan left out is absent, so only the commands needing it are refused"
    );
    assert_eq!(
        books.why_not(63_214),
        "Dhan's quote left out 63214",
        "a contract missing from the reply still reads as left out"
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
    assert!(parse(failed, &[96_649], &[]).is_err());
}

#[test]
fn a_book_out_of_price_order_is_left_out_with_the_reason_kept() {
    let crossed = r#""96649":{"depth":{
        "buy":[{"quantity":850,"orders":1,"price":11.3},{"quantity":425,"orders":1,"price":11.35}],
        "sell":[]}}"#;
    let books = parse(&reply(crossed), &[96_649], &[]).expect("the envelope itself is sound");
    assert!(
        books.read.is_empty(),
        "bids must fall level by level, so a crossed book is never handed to the walker"
    );
    assert_eq!(
        books.why_not(96_649),
        "Dhan's book for 96649 is out of price order",
        "the refusal must name the price order, not blame Dhan for leaving the contract out"
    );
}

#[test]
fn an_unusable_price_is_named_apart_from_a_crossed_book() {
    let unusable = r#""96649":{"depth":{
        "buy":[{"quantity":850,"orders":1,"price":1e30}],
        "sell":[]}}"#;
    let books = parse(&reply(unusable), &[96_649], &[]).expect("the envelope itself is sound");
    assert!(books.read.is_empty());
    assert!(
        books.why_not(96_649).contains("has an unusable price"),
        "a price that will not convert to paise reads as its own fault: {}",
        books.why_not(96_649)
    );
}

fn spot(segment: ExchangeSegment, id: &str) -> Subscription {
    Subscription {
        segment,
        security_id: id.to_owned(),
    }
}

fn riding(others: &str) -> Vec<u8> {
    format!(r#"{{"status":"success","data":{{"NSE_FNO":{{{CIPLA_1400_CE}}},{others}}}}}"#)
        .into_bytes()
}

#[test]
fn the_order_rows_are_read_under_the_segment_the_body_names() {
    assert_eq!(
        QUOTED_SEGMENT.as_str(),
        "NSE_FNO",
        "the typed rows are read under NSE_FNO, so the body must ask for that segment"
    );
    let body = body(
        &[96_649],
        &[
            spot(ExchangeSegment::IdxI, "13"),
            spot(ExchangeSegment::NseEq, "1394"),
        ],
    );
    assert_eq!(body.get("NSE_FNO"), Some(&vec![96_649]));
    assert_eq!(
        body.get("IDX_I"),
        Some(&vec![13]),
        "each spot goes as its own segment in the same request body"
    );
    assert_eq!(body.get("NSE_EQ"), Some(&vec![1_394]));
}

#[test]
fn a_quote_carrying_the_spots_reads_their_last_prices_beside_the_books() {
    let nifty = spot(ExchangeSegment::IdxI, "13");
    let cipla = spot(ExchangeSegment::NseEq, "694");
    let banknifty = spot(ExchangeSegment::IdxI, "25");
    let bytes = riding(
        r#""IDX_I":{"13":{"last_price":24512.35,"depth":{"buy":[],"sell":[]}}},
           "NSE_EQ":{"694":{"last_price":1402.1}}"#,
    );

    let quotes = parse(
        &bytes,
        &[96_649],
        &[nifty.clone(), cipla.clone(), banknifty.clone()],
    )
    .expect("a quote with spots riding");

    assert!(
        quotes.read.contains_key(&96_649),
        "the order rows are read as before"
    );
    assert_eq!(quotes.spots.get(&nifty), Some(&(2_451_235 * RUPEE / 100)));
    assert_eq!(quotes.spots.get(&cipla), Some(&(140_210 * RUPEE / 100)));
    assert!(
        !quotes.spots.contains_key(&banknifty),
        "a spot Dhan left out is absent, so the store keeps its old price and age"
    );
}

#[test]
fn a_spot_row_dhan_shapes_otherwise_never_fails_the_order_rows() {
    let nifty = spot(ExchangeSegment::IdxI, "13");
    let bytes = riding(
        r#""IDX_I":{"13":{"last_price":"24512.35","depth":{"buy":[{"quantity":null}]}}},
           "NSE_EQ":7"#,
    );

    let quotes = parse(&bytes, &[96_649], std::slice::from_ref(&nifty))
        .expect("a spot segment read as a value cannot fail the call");

    assert!(
        quotes.read.contains_key(&96_649),
        "an order confirmation must never fail because of a spot riding with it"
    );
    assert!(
        quotes.spots.is_empty(),
        "a price that is not a number is not a price"
    );
}

#[tokio::test]
async fn a_call_with_the_spots_riding_is_refused_past_a_thousand_instruments() {
    let client = reqwest::Client::new();
    let ask = QuoteAsk {
        client: &client,
        client_id: "unused",
        access_token: "unused",
        timeout: Duration::from_millis(1),
    };
    let ids: Vec<i32> = (1..=800).collect();
    let spots: Vec<Subscription> = (1..=218)
        .map(|id| spot(ExchangeSegment::NseEq, &id.to_string()))
        .collect();

    let refused = depths(&ask, &ids, &spots).await;

    let Err(Unread::NoAnswer(detail)) = refused else {
        panic!("1,018 instruments must be refused before anything is sent: {refused:?}");
    };
    assert!(
        detail.contains("1018 instruments") && detail.contains("nothing was sent"),
        "no answer arrived, so it must not read as Dhan refusing the spots: {detail}"
    );
}

#[test]
fn only_an_answer_dhan_sent_can_read_as_a_refusal_and_a_429_never_does() {
    let status = |code: u16| reqwest::StatusCode::from_u16(code).expect("a status code");
    assert_eq!(
        unread_of_status(status(429), "slow down".to_owned()),
        Unread::Throttled("slow down".to_owned()),
        "a 429 pauses the category; it says nothing about the spots"
    );
    for code in [400, 500, 503] {
        assert_eq!(
            unread_of_status(status(code), format!("HTTP {code}")),
            Unread::Refused(format!("HTTP {code}")),
            "Dhan answered {code}, so the answer arrived and refused; a 5xx stays on the safe side"
        );
    }
    for (code, body) in [(401, ""), (403, ""), (400, "DH-902")] {
        assert_eq!(
            unread_of_status(status(code), format!("HTTP {code}: {body}")),
            Unread::Refused(format!("HTTP {code}: {body}")),
            "Dhan answered {code} {body}: with one account, a refused session is a refused call"
        );
    }
    assert!(
        parse(br#"{"status":"failure"}"#, &[96_649], &[]).is_err(),
        "a status other than success is an answer that cannot be used"
    );
}

#[test]
fn a_quotes_last_trade_is_kept_with_its_time_in_ist() {
    let row = r#""96649":{"last_price":11.45,"last_trade_time":"05/10/2026 14:25:41","volume":46750,
        "depth":{"buy":[{"quantity":850,"orders":1,"price":11.4}],
                 "sell":[{"quantity":425,"orders":1,"price":11.5}]}}"#;
    let books = parse(&reply(row), &[96_649], &[]).expect("a well formed quote");
    let traded = books.traded[&96_649];

    assert_eq!(traded.last_price_units, Some(1_145 * RUPEE / 100));
    assert_eq!(traded.volume, Some(46_750));
    assert_eq!(
        traded.last_trade_at_s,
        Some(1_791_190_541),
        "14:25:41 IST on 2026-10-05 is 08:55:41 UTC"
    );
}

#[test]
fn a_contract_that_never_traded_has_no_trade_time() {
    assert_eq!(trade_time_of("01/01/1980 00:00:00"), None);
    assert_eq!(trade_time_of("5/10/2026"), None);
    assert_eq!(trade_time_of("05/10/2026 25:00:00"), None);
    assert_eq!(trade_time_of(""), None);
}
