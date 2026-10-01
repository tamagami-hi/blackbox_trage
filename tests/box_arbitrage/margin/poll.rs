use std::sync::{Arc, Mutex};

use futures_util::future::BoxFuture;

use super::*;
use crate::box_arbitrage::execution::orders::{Command, EntryOrder};
use crate::box_arbitrage::execution::synthetic::entry_book;
use crate::box_arbitrage::execution::walkthrough::order;
use crate::box_arbitrage::margin::exact::{Books, Exact};
use crate::dhan::quotes::{MAX_BOXES_PER_QUOTE, MAX_CONTRACTS_PER_QUOTE, Quotes};

#[derive(Default)]
struct Carrying {
    riders: Vec<Legs>,
    asked: Mutex<Vec<Vec<i32>>>,
    tracked: Mutex<Vec<(Vec<i32>, i64)>>,
}

impl Measure for Carrying {
    fn measure<'call>(&'call self, _: &'call EntryOrder) -> BoxFuture<'call, Exact> {
        Box::pin(async { Exact::Measured(crate::common::money::Money::from_rupees(1)) })
    }
}

impl Quote for Carrying {
    fn quote_many<'call>(
        &'call self,
        security_ids: &'call [i32],
        _: &'call [crate::dhan::instruments::subscription::Subscription],
    ) -> BoxFuture<'call, Books> {
        self.asked
            .lock()
            .expect("unpoisoned")
            .push(security_ids.to_vec());
        let depth = entry_book()[0].depth;
        let read = security_ids.iter().map(|id| (*id, depth)).collect();
        Box::pin(async move {
            Books::Read(Quotes {
                read,
                ..Quotes::default()
            })
        })
    }
}

impl Track for Carrying {
    fn riders(&self) -> Vec<Legs> {
        self.riders.clone()
    }

    fn tracked(&self, read: &BTreeMap<i32, Depth>, at_ms: i64) {
        self.tracked
            .lock()
            .expect("unpoisoned")
            .push((read.keys().copied().collect(), at_ms));
    }
}

async fn idle_for(stage: Arc<Carrying>, windows: u32) -> Arc<Carrying> {
    let (keep, inbound) = mpsc::channel(4);
    let (outbound, _received) = mpsc::channel(4);
    let polling = Arc::clone(&stage);
    let running = tokio::spawn(async move {
        forward(
            inbound,
            outbound,
            polling.as_ref(),
            &SpotDesk::default(),
            |_| {},
        )
        .await;
    });
    let every = crate::dhan::accounts::poll_every();
    tokio::time::sleep(every * windows + every / 2).await;
    drop(keep);
    running.await.expect("the poll ends with its line");
    stage
}

#[tokio::test(start_paused = true)]
async fn with_legs_to_carry_and_no_command_the_poll_calls_once_a_window() {
    let stage = Arc::new(Carrying {
        riders: vec![[1, 2, 3, 4]],
        ..Carrying::default()
    });

    let stage = idle_for(stage, 3).await;

    let asked = stage.asked.lock().expect("unpoisoned").clone();
    assert_eq!(asked, vec![vec![1, 2, 3, 4]; 3], "one call a window");
    let tracked = stage.tracked.lock().expect("unpoisoned").clone();
    assert_eq!(tracked.len(), 3);
    assert!(tracked.iter().all(|(ids, _)| ids == &vec![1, 2, 3, 4]));
}

#[tokio::test(start_paused = true)]
async fn with_nothing_to_carry_an_idle_window_makes_no_call() {
    let stage = idle_for(Arc::new(Carrying::default()), 5).await;
    assert!(stage.asked.lock().expect("unpoisoned").is_empty());
}

fn entry(seed: i32) -> Command {
    let mut placed = order(&entry_book()).expect("the fixture prices");
    placed.proposal.identity.security_ids = [seed, seed + 1, seed + 2, seed + 3];
    Command::Enter(Box::new(placed))
}

#[tokio::test]
async fn commands_go_first_and_carried_legs_take_only_the_room_left() {
    let (sending, mut inbound) = mpsc::channel(4);
    sending
        .send(Ticketed {
            ticket: 1,
            command: entry(900_000),
        })
        .await
        .expect("open");
    let riders: Vec<Legs> = (0..MAX_BOXES_PER_QUOTE as i32)
        .map(|at| [at * 4, at * 4 + 1, at * 4 + 2, at * 4 + 3])
        .collect();

    let first = inbound.recv().await;
    let (gathered, carried) = gather(first, &mut inbound, 0, &riders);

    assert!(carried.is_none());
    assert!(
        [900_000, 900_001, 900_002, 900_003]
            .iter()
            .all(|id| gathered.ids().contains(id)),
        "the command's legs are asked first"
    );
    assert_eq!(gathered.ids().len(), MAX_BOXES_PER_QUOTE * BOX_LEGS);
    assert!(
        !gathered
            .ids()
            .contains(&(riders[MAX_BOXES_PER_QUOTE - 1][0])),
        "the last carried box has no room left after the command"
    );

    let spots = 218;
    let (with_spots, _) = gather(None, &mut inbound, spots, &riders);
    assert_eq!(
        with_spots.ids().len(),
        (MAX_CONTRACTS_PER_QUOTE - spots) / BOX_LEGS * BOX_LEGS,
        "218 spots leave room for 195 boxes"
    );
}

#[test]
fn the_quotes_kept_are_the_newest_of_the_legs_still_carried() {
    let depth = entry_book()[0].depth;
    let previous: QuotedLegs = [
        (1, QuotedLeg { depth, at_ms: 10 }),
        (9, QuotedLeg { depth, at_ms: 10 }),
    ]
    .into();
    let read = [(1, depth), (2, depth), (7, depth)].into();
    let riding = [1, 2, 3].into();

    let kept = merged(&previous, &read, 20, &riding);

    assert_eq!(
        kept.iter()
            .map(|(id, leg)| (*id, leg.at_ms))
            .collect::<Vec<_>>(),
        vec![(1, 20), (2, 20)],
        "9 no longer rides and 7 never did; 3 has no quote yet"
    );
}
