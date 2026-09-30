use super::*;
use crate::box_arbitrage::execution::synthetic::entry_book;
use crate::box_arbitrage::execution::walkthrough::order;
use crate::box_arbitrage::watcher::support::{box_ladder, snapshot_with};
use crate::dhan::depth_packets::DeepLevels;
use crate::dhan::feed_packets::DEPTH_LEVELS;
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

fn passed(verdict: Verdict) -> Option<bool> {
    match verdict {
        Verdict::Deep(read) => Some(read.passed),
        Verdict::NotAnEntry | Verdict::NotComparable => None,
    }
}

#[test]
fn four_live_books_pass_on_their_own_walk_and_a_dear_book_refuses() {
    let entry = entry();
    let command = Command::Enter(Box::new(entry.clone()));

    let read = verdict(&command, Some(&snapshot_holding(&entry, 0, BOX_LEGS)));
    assert_eq!(passed(read), Some(true));
    let Verdict::Deep(read) = read else {
        unreachable!("a deep read")
    };
    assert!(read.net.is_some_and(|net| net >= entry.budgets.entry_gate));
    assert!(read.turnovers.is_some());
    assert_eq!(read.ages_us, [Some(0); BOX_LEGS]);

    assert_eq!(
        passed(verdict(
            &command,
            Some(&snapshot_holding(&entry, 50 * 100_000, BOX_LEGS))
        )),
        Some(false),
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

fn read(passed: bool, net_rupees: i64) -> Verdict {
    Verdict::Deep(DeepRead {
        passed,
        net: Some(crate::common::money::Money::from_rupees(net_rupees)),
        turnovers: None,
        ages_us: [None; BOX_LEGS],
    })
}

#[test]
fn each_verdict_is_counted_in_its_own_box_and_each_quoted_entry_records_its_net_gap() {
    use crate::common::money::Money;
    let mut agreement = Agreement::default();
    let quoted = Some(Money::from_rupees(1_000));
    for (verdict, quote_net) in [
        (read(true, 1_200), quoted),
        (read(false, 900), None),
        (read(true, 1_300), None),
        (read(true, 1_100), None),
        (read(false, 950), quoted),
        (Verdict::NotComparable, quoted),
        (Verdict::NotAnEntry, None),
    ] {
        agreement.entry(verdict, quote_net);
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
    assert_eq!(
        agreement.net_gaps,
        vec![
            Money::from_rupees(200).units(),
            Money::from_rupees(-50).units()
        ],
        "the 20-level net less the quote's, for each entry both priced"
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
fn each_contract_records_how_far_its_freshest_twenty_level_touch_sits_from_the_quote() {
    let depth = entry_book()[0].depth;
    let same = book_of(0, 7, &depth, 0);
    let moved = DeepQuote {
        age_us: Some(4_000),
        ..book_of(0, 7, &depth, 100_000)
    };
    let books = quoted(&[(7, depth)]);

    let apart = contracts(&books, &held_one(same), &held_one(moved), AT_MS);
    assert_eq!(apart.compared, 1);
    assert_eq!(
        apart.touch_gaps,
        vec![0, 100_000],
        "the answer's book, a rupee dearer at the ask, never matched against the quote"
    );
    assert_eq!(apart.deep_ages_us, vec![4_000]);
    let last = apart
        .last_disagreement
        .expect("the gap is kept as the last disagreement");
    assert_eq!(
        last.quote,
        [depth[0].bid.price_units, depth[0].ask.price_units]
    );
    assert_eq!(
        last.deep[1],
        depth[0].ask.price_units.map(|ask| ask + 100_000)
    );

    let level = contracts(&books, &held_one(moved), &held_one(same), AT_MS);
    assert_eq!(level.touch_gaps, vec![0, 0]);
    assert!(level.last_disagreement.is_none());
}

#[test]
fn an_entry_records_what_each_source_priced_it_at_leg_by_leg() {
    let entry = entry();
    let command = Command::Enter(Box::new(entry.clone()));
    let deep = verdict(&command, Some(&snapshot_holding(&entry, 0, BOX_LEGS)));
    let fed = (
        entry.proposal.legs.map(|leg| leg.reference_turnover),
        entry.proposal.expected_net,
    );
    let quoted = crate::box_arbitrage::margin::confirm::confirm_entry(
        entry.clone(),
        &entry.proposal.legs.map(|leg| leg.depth),
    )
    .expect("the quote shows the feed's book");

    let sources = sources_of(fed, deep, &quoted);

    assert_eq!(sources.feed_net_units, entry.proposal.expected_net.units());
    assert_eq!(
        sources.quote_net_units,
        Some(quoted.proposal.expected_net.units())
    );
    assert_eq!(sources.deep_passed, Some(true));
    for (at, leg) in sources.legs.iter().enumerate() {
        assert_eq!(
            leg.quote_turnover_units,
            Some(quoted.proposal.legs[at].reference_turnover.units())
        );
        assert!(leg.deep_turnover_units.is_some(), "leg {at}");
        assert_eq!(leg.deep_age_us, Some(0));
    }

    let unread = sources_of(fed, Verdict::NotComparable, &quoted);
    assert_eq!((unread.deep_net_units, unread.deep_passed), (None, None));
    assert!(
        unread
            .legs
            .iter()
            .all(|leg| leg.deep_turnover_units.is_none())
    );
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
