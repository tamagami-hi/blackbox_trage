use super::*;
use crate::dhan::quotes::Traded;

fn quoted_with_trades(ids: [i32; BOX_LEGS], ages_s: [i64; BOX_LEGS]) -> Books {
    let book = entry_book();
    let now_s = now_millis() / 1_000;
    let mut quotes = crate::dhan::quotes::Quotes {
        at_ms: Some(now_millis()),
        ..crate::dhan::quotes::Quotes::default()
    };
    for (at, id) in ids.into_iter().enumerate() {
        quotes.read.insert(id, book[at].depth);
        quotes.traded.insert(
            id,
            Traded {
                last_price_units: book[at].depth[0].bid.price_units,
                last_trade_at_s: Some(now_s - ages_s[at]),
                volume: Some(9_000),
            },
        );
    }
    Books::Read(quotes)
}

fn proving(seconds: u32) -> EntryOrder {
    let mut placed = admitted(500_000);
    placed.execution.trade_proof_seconds = Some(seconds);
    placed
}

#[tokio::test]
async fn an_entry_whose_leg_has_not_traded_lately_is_refused_at_the_quote_and_held() {
    let ids = admitted(0).proposal.identity.security_ids;
    let stage = Arc::new(Scripted {
        books: Some(quoted_with_trades(ids, [5, 5, 600, 5])),
        ..Scripted::default()
    });
    let seen = through(
        Arc::clone(&stage),
        vec![(1, Command::Enter(Box::new(proving(60))))],
    )
    .await;

    let Command::QuoteRefused(refusal) = &seen[0].command else {
        panic!("the entry is refused, not sent");
    };
    assert!(
        refusal.detail.contains("K2 PE") && refusal.detail.contains("trade proof"),
        "{}",
        refusal.detail
    );
    assert!(
        refusal
            .refutation
            .until_ms
            .is_some_and(|until| until >= now_millis() + 59_000),
        "held for the proof window, so its quote is not asked for again at once"
    );
}

#[tokio::test]
async fn a_proven_entry_goes_on_with_each_legs_quoted_book_and_last_trade_journalled() {
    let ids = admitted(0).proposal.identity.security_ids;
    let stage = Arc::new(Scripted {
        books: Some(quoted_with_trades(ids, [5, 5, 5, 5])),
        ..Scripted::default()
    });
    let seen = through(
        Arc::clone(&stage),
        vec![(1, Command::Enter(Box::new(proving(60))))],
    )
    .await;

    let Command::Enter(entered) = &seen[0].command else {
        panic!("the entry goes on to the executioner");
    };
    let sources = entered.sources.as_deref().expect("the sources are kept");
    assert!(sources.quoted_at_ms.is_some(), "the quote's own time");
    let book = entry_book();
    for (at, leg) in sources.legs.iter().enumerate() {
        let quoted = leg.quoted.expect("each leg's quoted book");
        let resting = match entered.proposal.legs[at].side {
            Side::Buy => book[at].depth[0].ask,
            Side::Sell => book[at].depth[0].bid,
        };
        assert_eq!(
            quoted.resting[0],
            [
                resting.price_units.expect("priced"),
                i64::from(resting.quantity)
            ],
            "the side the leg trades against, best level first"
        );
        assert_eq!(quoted.volume, Some(9_000));
        assert!(quoted.last_trade_at_s.is_some());
    }
}
