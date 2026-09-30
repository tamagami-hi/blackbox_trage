use std::sync::Arc;
use std::sync::Mutex;

use super::*;
use crate::box_arbitrage::execution::orders::{Because, Command, RetryCheck, RetryOrder};
use crate::box_arbitrage::execution::share::UnconfirmedBox;
use crate::box_arbitrage::execution::synthetic::entry_book;
use crate::box_arbitrage::execution::walkthrough::order;
use crate::box_arbitrage::margin::agreement::Compare;
use crate::box_arbitrage::margin::exact::{Books, Exact, Measure, Quote};
use crate::common::depth::Side;
use crate::common::money::Money;
use futures_util::future::BoxFuture;
use tokio::sync::mpsc;

const PAUSED_UNTIL: i64 = 1_790_000_005_000;

#[derive(Default)]
struct Scripted {
    asked: Mutex<Vec<Vec<i32>>>,
    asked_spots: Mutex<Vec<usize>>,
    measured: Mutex<u32>,
    leave_out: Option<i32>,
    crossed: Option<i32>,
    books: Option<Books>,
    spots_answer: Option<Books>,
    measure_pause_ms: u64,
    pacer: Option<crate::dhan::pacing::Pacer>,
    snapshot: Option<Arc<crate::market_data::snapshot::EvaluationSnapshot>>,
}

impl Measure for Scripted {
    fn measure<'call>(&'call self, _: &'call EntryOrder) -> BoxFuture<'call, Exact> {
        *self.measured.lock().expect("unpoisoned") += 1;
        Box::pin(async move {
            if let Some(pacer) = &self.pacer {
                return crate::box_arbitrage::margin::exact::measured_within(
                    pacer,
                    crate::dhan::pacing::Bucket::of_margin_calculator(),
                    async { Ok(Money::from_rupees(1)) },
                )
                .await;
            }
            if self.measure_pause_ms > 0 {
                tokio::time::sleep(std::time::Duration::from_millis(self.measure_pause_ms)).await;
            }
            Exact::Measured(Money::from_rupees(1))
        })
    }
}

impl Compare for Scripted {
    fn latest(&self) -> Option<Arc<crate::market_data::snapshot::EvaluationSnapshot>> {
        self.snapshot.clone()
    }
}

impl Quote for Scripted {
    fn quote_many<'call>(
        &'call self,
        security_ids: &'call [i32],
        spots: &'call [crate::dhan::instruments::subscription::Subscription],
    ) -> BoxFuture<'call, Books> {
        self.asked
            .lock()
            .expect("unpoisoned")
            .push(security_ids.to_vec());
        self.asked_spots
            .lock()
            .expect("unpoisoned")
            .push(spots.len());
        let scripted = if spots.is_empty() {
            self.books.clone()
        } else {
            self.spots_answer.clone().or_else(|| self.books.clone())
        };
        let leave_out = self.leave_out;
        let crossed = self.crossed;
        let asked = security_ids.to_vec();
        Box::pin(async move {
            if let Some(books) = scripted {
                return books;
            }
            let book = entry_book();
            let mut quotes = crate::dhan::quotes::Quotes {
                spots: spots
                    .iter()
                    .map(|spot| (spot.clone(), 2_450_000_000))
                    .collect(),
                ..crate::dhan::quotes::Quotes::default()
            };
            for (at, id) in asked.iter().enumerate() {
                if Some(*id) == leave_out {
                    continue;
                }
                if Some(*id) == crossed {
                    quotes
                        .unusable
                        .insert(*id, "is out of price order".to_owned());
                    continue;
                }
                quotes.read.insert(*id, book[at % BOX_LEGS].depth);
            }
            Books::Read(quotes)
        })
    }
}

fn admitted(headroom_rupees: i64) -> EntryOrder {
    let mut placed = order(&entry_book()).expect("the fixture prices");
    placed.margin.headroom = Some(Money::from_rupees(headroom_rupees));
    placed.budgets.entry_gate = placed.proposal.expected_net;
    placed
}

fn retry_waiting() -> RetryOrder {
    let held = UnconfirmedBox {
        intent: Arc::from("2026-09-28-000001"),
        security_ids: [70_001, 70_002, 70_003, 70_004],
        sides: [Side::Buy, Side::Sell, Side::Buy, Side::Sell],
        quantity_units: 100,
        filled_units: [100, 0, 100, 100],
        turnover: [Money::ZERO; BOX_LEGS],
        reference_turnover: [Money::from_rupees(1); BOX_LEGS],
        expected_net: Money::from_rupees(1_200),
        entry_gate: Money::from_rupees(1_200),
        card: crate::common::fees::DHAN_NSE_OPTIONS,
        rewinding: false,
        awaiting_retry: true,
        retries: 0,
        retry_paused_until_ms: None,
    };
    RetryOrder {
        intent: Arc::clone(&held.intent),
        attempt: 1,
        legs: [None; BOX_LEGS],
        check: RetryCheck {
            held,
            retry_percent: 95,
        },
    }
}

fn status_read() -> Command {
    Command::Verify(Arc::from("2026-09-23-7"))
}

async fn through(stage: Arc<Scripted>, commands: Vec<(u64, Command)>) -> Vec<Ticketed> {
    through_a_line_of(16, stage, commands, SpotDesk::default()).await
}

async fn through_a_line_of(
    capacity: usize,
    stage: Arc<Scripted>,
    commands: Vec<(u64, Command)>,
    desk: SpotDesk,
) -> Vec<Ticketed> {
    let (inbound_send, inbound) = mpsc::channel(capacity);
    let (outbound, mut received) = mpsc::channel(16);
    for (ticket, command) in commands {
        inbound_send
            .send(Ticketed { ticket, command })
            .await
            .expect("the stage is listening");
    }
    drop(inbound_send);
    let quoting = Arc::clone(&stage);
    let forwarding = tokio::spawn(async move {
        forward(inbound, outbound, quoting.as_ref(), &desk, |_| {}).await;
    });
    let mut seen = Vec::new();
    while let Some(queued) = received.recv().await {
        seen.push(queued);
    }
    forwarding.await.expect("the stage finishes");
    seen
}

#[tokio::test]
async fn every_waiting_command_is_quoted_in_one_call_and_forwarded_in_ticket_order() {
    let stage = Arc::new(Scripted::default());
    let seen = through(
        Arc::clone(&stage),
        vec![
            (1, Command::Enter(Box::new(admitted(500_000)))),
            (2, status_read()),
            (3, Command::Enter(Box::new(admitted(500_000)))),
            (4, Command::Enter(Box::new(admitted(500_000)))),
        ],
    )
    .await;

    let asked = stage.asked.lock().expect("unpoisoned").clone();
    assert_eq!(
        asked.len(),
        1,
        "four commands behind one another cost one quote call, not three"
    );
    assert_eq!(
        asked[0],
        admitted(0).proposal.identity.security_ids.to_vec(),
        "the call carries the union of the contracts, de-duplicated"
    );
    assert_eq!(
        seen.iter()
            .map(|queued| queued.ticket)
            .collect::<Vec<u64>>(),
        vec![1, 2, 3, 4],
        "ticket order survives, so the watcher's in-flight ledger stays true"
    );
    assert_eq!(
        seen[1].command.label(),
        "status read",
        "a command that needs no quote keeps its place in the middle of a batch"
    );
    assert_eq!(*stage.measured.lock().expect("unpoisoned"), 3);
}

#[tokio::test]
async fn a_contract_dhan_left_out_refuses_only_the_commands_that_need_it() {
    let ids = admitted(0).proposal.identity.security_ids;
    let stage = Arc::new(Scripted {
        leave_out: Some(ids[2]),
        ..Scripted::default()
    });
    let seen = through(
        Arc::clone(&stage),
        vec![
            (1, Command::Enter(Box::new(admitted(500_000)))),
            (2, status_read()),
        ],
    )
    .await;

    assert_eq!(seen[0].command.label(), "quote refusal");
    assert_eq!(
        seen[1].command.label(),
        "status read",
        "one unreadable book must not refuse a command that needed no quote"
    );
    let Command::QuoteRefused(refusal) = &seen[0].command else {
        panic!("the entry is refused");
    };
    assert_eq!(refusal.because, Because::Unquoted);
    assert_eq!(
        refusal.refutation.until_ms, None,
        "a book Dhan left out is not a rate limit, so it clears when the leg ticks"
    );
}

#[tokio::test]
async fn a_whole_call_held_by_a_pause_refuses_the_entry_and_pauses_the_retry() {
    let stage = Arc::new(Scripted {
        books: Some(Books::Held {
            detail: "HTTP 429".to_owned(),
            until_ms: PAUSED_UNTIL,
        }),
        ..Scripted::default()
    });
    let seen = through(
        Arc::clone(&stage),
        vec![
            (1, Command::Enter(Box::new(admitted(500_000)))),
            (2, Command::Retry(Box::new(retry_waiting()))),
        ],
    )
    .await;

    assert_eq!(seen[0].command.label(), "quote refusal");
    let Command::RetryPaused(paused) = &seen[1].command else {
        panic!(
            "a retry waits out the pause rather than rewinding (ENT-6 decision 8): {}",
            seen[1].command.label()
        );
    };
    assert_eq!(paused.until_ms, PAUSED_UNTIL);
    assert_eq!(paused.attempt, 1);
    let Command::QuoteRefused(refusal) = &seen[0].command else {
        panic!("the entry is refused");
    };
    assert_eq!(refusal.refutation.until_ms, Some(PAUSED_UNTIL));
    assert_eq!(
        *stage.measured.lock().expect("unpoisoned"),
        0,
        "nothing is measured when the quote never came"
    );
}

#[tokio::test]
async fn a_retry_whose_quote_got_no_answer_still_rewinds() {
    let stage = Arc::new(Scripted {
        books: Some(Books::Unquoted("the call timed out".to_owned())),
        ..Scripted::default()
    });
    let seen = through(
        Arc::clone(&stage),
        vec![(1, Command::Retry(Box::new(retry_waiting())))],
    )
    .await;
    assert!(
        matches!(&seen[0].command, Command::Rewind(_, RewindReason::Unquoted)),
        "only a pause is waited out; an unread quote is not a pause: {}",
        seen[0].command.label()
    );
}

#[tokio::test(start_paused = true)]
async fn the_entries_margins_are_measured_at_the_same_time_not_one_after_another() {
    let stage = Arc::new(Scripted {
        measure_pause_ms: 1_000,
        ..Scripted::default()
    });
    let began = tokio::time::Instant::now();
    let seen = through(
        Arc::clone(&stage),
        vec![
            (1, Command::Enter(Box::new(admitted(500_000)))),
            (2, Command::Enter(Box::new(admitted(500_000)))),
            (3, Command::Enter(Box::new(admitted(500_000)))),
        ],
    )
    .await;
    let took = tokio::time::Instant::now().duration_since(began);

    assert_eq!(seen.len(), 3);
    assert_eq!(*stage.measured.lock().expect("unpoisoned"), 3);
    assert!(
        took < std::time::Duration::from_millis(1_500),
        "three one-second margin calls took {took:?}; measured together they cost about one, so \
         the shared quote ages by one call rather than three"
    );
}

#[test]
fn a_batch_stops_at_the_documented_ceiling_of_boxes_and_contracts() {
    let mut gathered = Gathered::default();
    for seed in 0..MAX_BOXES_PER_QUOTE {
        let mut placed = admitted(500_000);
        let base = 90_000 + (seed as i32) * 4;
        placed.proposal.identity.security_ids = [base, base + 1, base + 2, base + 3];
        let command = Command::Enter(Box::new(placed));
        assert!(gathered.room_for(&command), "box {seed} must fit");
        gathered.take(Ticketed {
            ticket: seed as u64,
            command,
        });
    }
    let mut one_more = admitted(500_000);
    one_more.proposal.identity.security_ids = [1, 2, 3, 4];
    assert!(
        !gathered.room_for(&Command::Enter(Box::new(one_more))),
        "the {MAX_BOXES_PER_QUOTE}-box ceiling holds"
    );
    assert!(
        gathered.room_for(&status_read()),
        "a command that needs no quote always fits, so it is never held back"
    );
    assert_eq!(gathered.ids().len(), MAX_BOXES_PER_QUOTE * BOX_LEGS);
    assert!(gathered.ids().len() <= MAX_CONTRACTS_PER_QUOTE);
}

#[tokio::test(start_paused = true)]
async fn a_command_batched_with_an_entry_does_not_wait_out_a_margin_pause() {
    let pacer = crate::dhan::fixtures::idle();
    pacer
        .note_throttled(crate::dhan::pacing::Bucket::of_margin_calculator())
        .await;
    let stage = Arc::new(Scripted {
        pacer: Some(pacer),
        ..Scripted::default()
    });

    let began = tokio::time::Instant::now();
    let seen = through(
        Arc::clone(&stage),
        vec![
            (1, Command::Enter(Box::new(admitted(500_000)))),
            (2, status_read()),
        ],
    )
    .await;
    let took = tokio::time::Instant::now().duration_since(began);

    assert_eq!(
        seen.iter()
            .map(|queued| queued.ticket)
            .collect::<Vec<u64>>(),
        vec![1, 2],
        "ticket order holds whatever the margin permit does"
    );
    assert_eq!(seen[1].command.label(), "status read");
    assert!(
        took >= std::time::Duration::from_secs(2) && took < crate::dhan::pacing::pause(),
        "the batch took {took:?}; the margin permit is bounded at 2s, so the status read must not \
         wait out the {:?} pause",
        crate::dhan::pacing::pause()
    );
}

#[tokio::test]
async fn a_command_that_does_not_fit_the_batch_waits_for_the_next_one() {
    let over_the_ceiling = MAX_BOXES_PER_QUOTE + 1;
    let stage = Arc::new(Scripted::default());
    let queued = (0..over_the_ceiling)
        .map(|seed| {
            let mut placed = admitted(500_000);
            let base = 90_000 + (seed as i32) * 4;
            placed.proposal.identity.security_ids = [base, base + 1, base + 2, base + 3];
            (seed as u64 + 1, Command::Enter(Box::new(placed)))
        })
        .collect();
    let seen = through_a_line_of(
        over_the_ceiling + 1,
        Arc::clone(&stage),
        queued,
        SpotDesk::default(),
    )
    .await;

    let asked = stage.asked.lock().expect("unpoisoned").clone();
    assert_eq!(
        seen.len(),
        over_the_ceiling,
        "every command is forwarded, none dropped between batches"
    );
    assert_eq!(
        seen[over_the_ceiling - 1].command.label(),
        "enter",
        "the carried command is confirmed against its own books; before the carry it was refused \
         because the quote it was confirmed against never asked for its contracts"
    );
    assert_eq!(
        asked.len(),
        2,
        "the {over_the_ceiling}th box does not fit Dhan's ceiling, so it is quoted in a second call"
    );
    assert_eq!(asked[0].len(), MAX_BOXES_PER_QUOTE * BOX_LEGS);
    assert_eq!(
        asked[1],
        vec![
            90_000 + (MAX_BOXES_PER_QUOTE as i32) * 4,
            90_001 + (MAX_BOXES_PER_QUOTE as i32) * 4,
            90_002 + (MAX_BOXES_PER_QUOTE as i32) * 4,
            90_003 + (MAX_BOXES_PER_QUOTE as i32) * 4,
        ],
        "the carried command's own contracts are asked for, not left out of the call it is \
         confirmed against"
    );
    assert_eq!(
        seen.iter()
            .map(|queued| queued.ticket)
            .collect::<Vec<u64>>(),
        (1..=over_the_ceiling as u64).collect::<Vec<u64>>(),
        "ticket order holds across the two batches"
    );
    assert_eq!(
        *stage.measured.lock().expect("unpoisoned"),
        over_the_ceiling as u32
    );
}

#[tokio::test]
async fn a_crossed_book_refuses_only_its_own_box_and_names_the_price_order() {
    let ids = admitted(0).proposal.identity.security_ids;
    let stage = Arc::new(Scripted {
        crossed: Some(ids[2]),
        ..Scripted::default()
    });
    let seen = through(
        Arc::clone(&stage),
        vec![
            (1, Command::Enter(Box::new(admitted(500_000)))),
            (2, status_read()),
        ],
    )
    .await;

    let Command::QuoteRefused(refusal) = &seen[0].command else {
        panic!("the entry needing the crossed book is refused");
    };
    assert!(
        refusal
            .detail
            .contains(&format!("Dhan's book for {} is out of price order", ids[2])),
        "the refusal must name why the book was unusable, not say Dhan left it out: {}",
        refusal.detail
    );
    assert_eq!(
        seen[1].command.label(),
        "status read",
        "one unusable book must not refuse a command that needed no quote"
    );
}

fn the_days_spots() -> Vec<crate::dhan::instruments::subscription::Subscription> {
    (1..=218)
        .map(|id| crate::dhan::instruments::subscription::Subscription {
            segment: crate::dhan::instruments::segments::ExchangeSegment::NseEq,
            security_id: id.to_string(),
        })
        .collect()
}

fn due_desk() -> SpotDesk {
    let desk = SpotDesk::default();
    desk.carry(the_days_spots());
    desk.every(std::time::Duration::from_secs(3_600));
    desk
}

fn distinct_entries(count: usize) -> Vec<(u64, Command)> {
    (0..count)
        .map(|seed| {
            let mut placed = admitted(500_000);
            let base = 90_000 + (seed as i32) * 4;
            placed.proposal.identity.security_ids = [base, base + 1, base + 2, base + 3];
            (seed as u64 + 1, Command::Enter(Box::new(placed)))
        })
        .collect()
}

#[tokio::test]
async fn spots_ride_a_quote_call_only_when_due_and_once_an_interval() {
    let desk = due_desk();
    let stage = Arc::new(Scripted::default());

    through_a_line_of(4, Arc::clone(&stage), distinct_entries(1), desk.clone()).await;
    through_a_line_of(4, Arc::clone(&stage), distinct_entries(1), desk.clone()).await;

    assert_eq!(
        stage.asked_spots.lock().expect("unpoisoned").clone(),
        vec![218, 0],
        "the first call carries every spot of the day; the second comes inside the selector's \
         interval, so it carries none and its order confirmation parses no spot"
    );
    assert_eq!(
        desk.latest().priced(),
        218,
        "the riding call's answer reaches the spot store the selector centres on"
    );
}

#[tokio::test]
async fn a_quote_call_with_the_spots_riding_stays_within_a_thousand_instruments() {
    let stage = Arc::new(Scripted::default());
    let waiting = MAX_BOXES_PER_QUOTE + 1;

    let seen = through_a_line_of(
        waiting + 1,
        Arc::clone(&stage),
        distinct_entries(waiting),
        due_desk(),
    )
    .await;

    let asked = stage.asked.lock().expect("unpoisoned").clone();
    let spots = stage.asked_spots.lock().expect("unpoisoned").clone();
    assert_eq!(seen.len(), waiting, "every command is forwarded");
    assert_eq!(
        (asked[0].len(), spots[0]),
        (780, 218),
        "with 218 spots riding the call carries (1,000 - 218) / 4 = 195 boxes"
    );
    assert!(
        asked[0].len() + spots[0] <= MAX_CONTRACTS_PER_QUOTE,
        "{} contracts and {} spots exceed Dhan's {MAX_CONTRACTS_PER_QUOTE}",
        asked[0].len(),
        spots[0]
    );
    assert_eq!(
        asked[1..].iter().map(Vec::len).sum::<usize>(),
        (waiting - 195) * BOX_LEGS,
        "the boxes that did not fit are quoted next, with no spot, since the spots were carried"
    );
}

async fn through_noting(
    stage: Arc<Scripted>,
    commands: Vec<(u64, Command)>,
    desk: SpotDesk,
) -> (Vec<Ticketed>, Vec<String>) {
    let (inbound_send, inbound) = mpsc::channel(8);
    let (outbound, mut received) = mpsc::channel(8);
    for (ticket, command) in commands {
        inbound_send
            .send(Ticketed { ticket, command })
            .await
            .expect("the stage is listening");
    }
    drop(inbound_send);
    let notes = Arc::new(Mutex::new(Vec::new()));
    let noting = Arc::clone(&notes);
    let forwarding = tokio::spawn(async move {
        forward(inbound, outbound, stage.as_ref(), &desk, move |note| {
            if let Note::Problem(text) = note {
                noting.lock().expect("unpoisoned").push(text);
            }
        })
        .await;
    });
    let mut seen = Vec::new();
    while let Some(queued) = received.recv().await {
        seen.push(queued);
    }
    forwarding.await.expect("the stage finishes");
    let notes = notes.lock().expect("unpoisoned").clone();
    (seen, notes)
}

fn stopped_alerts(notes: &[String]) -> usize {
    notes
        .iter()
        .filter(|text| text.contains("stop riding the quotes for today"))
        .count()
}

#[tokio::test]
async fn a_riding_call_dhan_refuses_stops_the_riding_for_the_day_and_alerts_once() {
    let desk = due_desk();
    let stage = Arc::new(Scripted {
        spots_answer: Some(Books::Refused(
            "Dhan's quote answered HTTP 400: an unknown segment".to_owned(),
        )),
        ..Scripted::default()
    });

    let (first, first_notes) =
        through_noting(Arc::clone(&stage), distinct_entries(1), desk.clone()).await;
    let (second, second_notes) =
        through_noting(Arc::clone(&stage), distinct_entries(1), desk.clone()).await;

    assert_eq!(
        stage.asked_spots.lock().expect("unpoisoned").clone(),
        vec![218, 0],
        "once Dhan refused a call carrying the spots, the next confirmation goes without them"
    );
    assert_eq!(
        first[0].command.label(),
        "quote refusal",
        "the batch that met the refusal is held as an unquoted batch always was"
    );
    assert_eq!(
        second[0].command.label(),
        "enter",
        "the spots never cost the next entry"
    );
    assert_eq!(
        stopped_alerts(&first_notes) + stopped_alerts(&second_notes),
        1,
        "one alert says the riding stopped, not one per confirmation"
    );
}

#[tokio::test]
async fn a_riding_call_that_got_no_answer_does_not_stop_the_riding() {
    let desk = due_desk();
    let stage = Arc::new(Scripted {
        spots_answer: Some(Books::Unquoted(
            "the Dhan quote request failed: operation timed out".to_owned(),
        )),
        ..Scripted::default()
    });

    let (_, first_notes) =
        through_noting(Arc::clone(&stage), distinct_entries(1), desk.clone()).await;
    let (_, second_notes) =
        through_noting(Arc::clone(&stage), distinct_entries(1), desk.clone()).await;

    assert_eq!(
        stage.asked_spots.lock().expect("unpoisoned").clone(),
        vec![218, 218],
        "a timeout or a connection error is no answer, so the spots did not cause it and ride \
         the next call"
    );
    assert_eq!(
        stopped_alerts(&first_notes) + stopped_alerts(&second_notes),
        0
    );
}

#[test]
fn the_alert_says_the_spots_stopped_riding_and_who_carries_them_now() {
    let text =
        riding_stopped("Dhan's quote answered HTTP 400: an unknown segment").render(1_790_000_000);

    assert!(text.starts_with("PROBLEM · feed"), "{text}");
    assert!(
        text.contains("stop riding the quotes for today")
            && text.contains("HTTP 400")
            && text.contains("the selector's own spot call carries them each interval instead")
            && text.contains("the day's reset lets them ride again"),
        "{text}"
    );
}

#[tokio::test]
async fn an_unwind_too_big_for_dhans_five_levels_walks_the_agreeing_twenty_level_book() {
    use crate::box_arbitrage::execution::orders::{UnwindLeg, UnwindOrder};
    use crate::box_arbitrage::strategy::box_math::Role;
    use crate::dhan::feed_packets::{DEPTH_LEVELS, DepthSide};
    let depth = entry_book()[1].depth;
    let selling = UnwindLeg {
        role: Role::UpperCall,
        side: Side::Sell,
        security_id: 57_100,
        quantity_units: 150,
        limit: None,
        reference_turnover: Money::ZERO,
        depth,
        tick_units: 5_000,
    };
    let idle = |security_id| UnwindLeg {
        security_id,
        quantity_units: 0,
        ..selling
    };
    let unwind = Command::Unwind(Box::new(UnwindOrder {
        intent: Arc::from("2026-09-30-000001"),
        legs: [idle(57_101), selling, idle(57_102), idle(57_103)],
        reference_credit: Money::ZERO,
        card: crate::common::fees::DHAN_NSE_OPTIONS,
    }));
    let quotes = Books::Read(crate::dhan::quotes::Quotes {
        read: [57_100, 57_101, 57_102, 57_103]
            .map(|id| (id, depth))
            .into_iter()
            .collect(),
        ..crate::dhan::quotes::Quotes::default()
    });
    let rupee = crate::common::money::PRICE_UNITS_PER_RUPEE as i64;
    let bids = std::array::from_fn(|level| match level.checked_sub(DEPTH_LEVELS) {
        None => depth[level].bid,
        Some(_) => DepthSide {
            price_units: Some(98 * rupee),
            quantity: 60,
            orders: 1,
        },
    });
    let mut snapshot = crate::box_arbitrage::watcher::support::snapshot_with(
        5,
        500,
        &crate::box_arbitrage::watcher::support::box_ladder,
    );
    snapshot.deep = vec![crate::market_data::deep::DeepQuote {
        at: 0,
        security_id: 57_100,
        bids,
        asks: std::array::from_fn(|level| {
            depth
                .get(level)
                .map_or_else(DepthSide::default, |five| five.ask)
        }),
        live: true,
        revision: 1,
        age_us: Some(0),
    }];
    let stage = Arc::new(Scripted {
        books: Some(quotes),
        snapshot: Some(Arc::new(snapshot)),
        ..Scripted::default()
    });

    let seen = through(stage, vec![(1, unwind)]).await;

    let [
        Ticketed {
            command: Command::Unwind(order),
            ..
        },
    ] = seen.as_slice()
    else {
        panic!("the unwind is forwarded: {seen:?}");
    };
    assert_eq!(
        order.legs[1].limit.map(crate::common::money::Price::units),
        Some(98 * rupee),
        "150 units walk past the five levels' 100 onto the twenty's 98 bid"
    );
}
