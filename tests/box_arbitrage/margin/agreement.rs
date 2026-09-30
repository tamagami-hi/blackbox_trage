use super::*;
use crate::box_arbitrage::execution::synthetic::entry_book;
use crate::box_arbitrage::execution::walkthrough::order;
use crate::box_arbitrage::watcher::support::{box_ladder, snapshot_with};
use crate::dhan::depth_packets::DeepLevels;
use crate::dhan::feed_packets::DepthSide;
use crate::dhan::quotes::Quotes;

const AT_MS: i64 = 1_790_000_000_000;

fn levels(sides: impl Fn(usize) -> DepthSide) -> DeepLevels {
    std::array::from_fn(|level| {
        if level < DEPTH_LEVELS {
            sides(level)
        } else {
            DepthSide::default()
        }
    })
}

fn book_of(at: usize, security_id: i32, depth: &Depth, ask_shift_units: i64) -> DeepQuote {
    DeepQuote {
        at,
        security_id,
        bids: levels(|level| depth[level].bid),
        asks: levels(|level| DepthSide {
            price_units: depth[level]
                .ask
                .price_units
                .map(|ask| ask + ask_shift_units),
            ..depth[level].ask
        }),
        live: true,
        revision: 1,
        age_us: Some(0),
    }
}

fn entry() -> EntryOrder {
    let mut entry = order(&entry_book()).expect("the fixture prices");
    entry.budgets.entry_gate = crate::common::money::Money::from_rupees(1_000);
    entry
}

fn snapshot_holding(entry: &EntryOrder, ask_shift_units: i64, legs: usize) -> EvaluationSnapshot {
    let mut snapshot = snapshot_with(5, 500, &box_ladder);
    snapshot.deep = entry
        .proposal
        .legs
        .iter()
        .take(legs)
        .enumerate()
        .map(|(at, leg)| book_of(at, leg.security_id, &leg.depth, ask_shift_units))
        .collect();
    snapshot
}

#[test]
fn four_live_books_that_agree_with_the_quote_pass_and_a_dear_book_refuses() {
    let entry = entry();
    let command = Command::Enter(Box::new(entry.clone()));

    assert_eq!(
        verdict(&command, Some(&snapshot_holding(&entry, 0, BOX_LEGS))),
        Verdict::Deep(true)
    );
    assert_eq!(
        verdict(
            &command,
            Some(&snapshot_holding(&entry, 50 * 100_000, BOX_LEGS))
        ),
        Verdict::Deep(false),
        "every ask ₹50 dearer on the 20-level book leaves the box under its gate"
    );
    assert_eq!(
        verdict(&command, Some(&snapshot_holding(&entry, 0, BOX_LEGS - 1))),
        Verdict::NotComparable,
        "an entry without four live 20-level books is not comparable"
    );
    assert_eq!(verdict(&command, None), Verdict::NotComparable);
    assert_eq!(
        verdict(&Command::Verify(Arc::from("box")), None),
        Verdict::NotAnEntry
    );
}

#[test]
fn each_verdict_is_counted_in_its_own_box_and_only_entries_count() {
    let mut agreement = Agreement::default();
    for (verdict, quote_passed) in [
        (Verdict::Deep(true), true),
        (Verdict::Deep(false), false),
        (Verdict::Deep(true), false),
        (Verdict::Deep(true), false),
        (Verdict::Deep(false), true),
        (Verdict::NotComparable, true),
        (Verdict::NotAnEntry, false),
    ] {
        agreement.entry(verdict, quote_passed);
    }

    assert_eq!(
        (
            agreement.both_passed,
            agreement.both_refused,
            agreement.deep_passed_quote_refused,
            agreement.deep_refused_quote_passed,
            agreement.not_comparable,
        ),
        (1, 1, 2, 1, 1),
        "20-level passed with the quote refusing is the count that matters for trusting the book"
    );
}

fn quoted(depths: &[(i32, Depth)]) -> Books {
    Books::Read(Quotes {
        read: depths.iter().copied().collect(),
        ..Quotes::default()
    })
}

fn held_one(book: DeepQuote) -> Held {
    [(book.security_id, book)].into_iter().collect()
}

#[test]
fn a_touch_agrees_if_it_matched_at_send_or_at_answer_and_a_miss_keeps_the_answers_book() {
    let depth = entry_book()[0].depth;
    let same = book_of(0, 7, &depth, 0);
    let moved = book_of(0, 7, &depth, 100_000);
    let books = quoted(&[(7, depth)]);

    let at_send = contracts(&books, &held_one(same), &held_one(moved), AT_MS);
    assert_eq!((at_send.compared, at_send.touch_agreed), (1, 1));
    let at_answer = contracts(&books, &held_one(moved), &held_one(same), AT_MS);
    assert_eq!((at_answer.compared, at_answer.touch_agreed), (1, 1));

    let further = book_of(0, 7, &depth, 200_000);
    let neither = contracts(&books, &held_one(moved), &held_one(further), AT_MS);
    assert_eq!((neither.compared, neither.touch_agreed), (1, 0));
    let last = neither.last_disagreement.expect("a disagreement is kept");
    assert_eq!(
        last.quote,
        [depth[0].bid.price_units, depth[0].ask.price_units]
    );
    assert_eq!(
        last.deep[1],
        depth[0].ask.price_units.map(|ask| ask + 200_000),
        "the book as it stood when the answer arrived"
    );
}

#[test]
fn five_levels_fail_on_a_quantity_even_when_the_touch_agrees() {
    let depth = entry_book()[0].depth;
    let mut thinner = book_of(0, 7, &depth, 0);
    thinner.bids[1].quantity += 1;

    let agreement = contracts(
        &quoted(&[(7, depth)]),
        &held_one(thinner),
        &Held::new(),
        AT_MS,
    );

    assert_eq!(agreement.touch_agreed, 1);
    assert_eq!(agreement.five_agreed, 0);
}

#[test]
fn a_contract_with_no_live_twenty_level_book_is_not_compared() {
    let depth = entry_book()[0].depth;
    let agreement = contracts(&quoted(&[(7, depth)]), &Held::new(), &Held::new(), AT_MS);
    assert!(agreement.is_empty());
}

#[test]
fn an_exit_takes_each_legs_freshest_live_book_whatever_it_shows() {
    let depth = entry_book()[0].depth;
    let at = |security_id, revision| DeepQuote {
        revision,
        ..book_of(0, security_id, &depth, 100_000)
    };
    let at_send: Held = [(11, at(11, 1)), (12, at(12, 1))].into();
    let at_answer: Held = [(11, at(11, 2)), (13, at(13, 2))].into();

    let freshest = freshest([11, 12, 13, 14], (&at_send, &at_answer));

    assert_eq!(
        freshest.map(|book| book.map(|found| found.revision)),
        [Some(2), Some(1), Some(2), None],
        "the answer's book first, then the send's; a rupee dearer than the quote changes nothing"
    );
}
