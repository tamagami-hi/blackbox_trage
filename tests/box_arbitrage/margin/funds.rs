use std::collections::VecDeque;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::*;
use crate::dhan::funds::Funds;

fn broker(available_rupees: i64) -> Funds {
    Funds {
        available: Money::from_rupees(available_rupees),
        utilised: Some(Money::from_rupees(15_000)),
        sod_limit: None,
        collateral: None,
        receivable: None,
        blocked_payout: None,
        withdrawable: None,
    }
}

#[test]
fn live_rebases_on_the_broker_plus_what_was_held_when_it_answered() {
    let state = FundState::default().reconciled(broker(98_000), Some(Money::from_rupees(45_000)));
    assert_eq!(
        state.account_available(Mode::Live),
        Some(Money::from_rupees(143_000)),
        "the broker's available already excludes the ₹45,000 our open box holds, and headroom \
         subtracts that reservation again, so it is added back once"
    );
    assert_eq!(
        state.account_available(Mode::Paper),
        None,
        "paper keeps today's behaviour"
    );
}

#[test]
fn a_failed_read_keeps_the_last_broker_figure_and_says_why() {
    let good = FundState::default().reconciled(broker(98_000), Some(Money::ZERO));
    let failed = good.failed("HTTP 500".to_owned());
    assert_eq!(failed.funds, good.funds);
    assert_eq!(failed.failure.as_deref(), Some("HTTP 500"));
    assert_eq!(failed.reads, 2);
    assert_eq!(
        FundState::default().account_available(Mode::Live),
        None,
        "never read is unknown, which admits nothing"
    );
}

struct Reply {
    answer: Result<Funds, Refusal>,
    meanwhile: Option<Exposure>,
}

fn answered(available_rupees: i64) -> Reply {
    Reply {
        answer: Ok(broker(available_rupees)),
        meanwhile: None,
    }
}

fn refused(detail: &str) -> Reply {
    Reply {
        answer: Err(Refusal::Failed(detail.to_owned())),
        meanwhile: None,
    }
}

struct Scripted {
    replies: Mutex<VecDeque<Reply>>,
    calls: Arc<AtomicUsize>,
    exposure: Arc<watch::Sender<Arc<Exposure>>>,
}

impl ReadFunds for Scripted {
    fn read(&self) -> BoxFuture<'_, Result<Funds, Refusal>> {
        Box::pin(async move {
            self.calls.fetch_add(1, Ordering::SeqCst);
            let next = self.replies.lock().expect("the script").pop_front();
            let Some(reply) = next else {
                return Err(Refusal::Failed("nothing more was scripted".to_owned()));
            };
            if let Some(meanwhile) = reply.meanwhile {
                self.exposure.send_replace(Arc::new(meanwhile));
            }
            reply.answer
        })
    }
}

struct Bench {
    exposure: Arc<watch::Sender<Arc<Exposure>>>,
    published: watch::Receiver<Arc<FundState>>,
    calls: Arc<AtomicUsize>,
}

impl Bench {
    fn start(at: Exposure, replies: Vec<Reply>) -> Self {
        let (exposure, watched) = watch::channel(Arc::new(at));
        let exposure = Arc::new(exposure);
        let (published, read) = watch::channel(Arc::new(FundState::default()));
        let calls = Arc::new(AtomicUsize::new(0));
        let reader = Scripted {
            replies: Mutex::new(replies.into()),
            calls: Arc::clone(&calls),
            exposure: Arc::clone(&exposure),
        };
        tokio::spawn(run(reader, watched, published, |_, _| {}));
        Self {
            exposure,
            published: read,
            calls,
        }
    }

    fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }

    fn account(&self) -> Option<Money> {
        self.published.borrow().account_available(Mode::Live)
    }

    fn failure(&self) -> Option<String> {
        self.published.borrow().failure.clone()
    }

    fn publish(&self, at: Exposure) {
        self.exposure.send_replace(Arc::new(at));
    }
}

fn standing(resolved: usize, held_rupees: i64, mid_way: bool) -> Exposure {
    Exposure {
        resolved,
        live_held: Some(Money::from_rupees(held_rupees)),
        live_mid_way: mid_way,
        mode: Mode::Live,
        ..Exposure::default()
    }
}

async fn settle() {
    tokio::time::sleep(Duration::from_millis(10)).await;
}

#[tokio::test(start_paused = true)]
async fn a_failed_read_is_tried_again_every_five_seconds_until_one_lands() {
    let bench = Bench::start(
        standing(0, 0, false),
        vec![refused("HTTP 500"), refused("timed out"), answered(98_000)],
    );
    settle().await;
    assert_eq!(bench.calls(), 1);
    assert_eq!(bench.failure().as_deref(), Some("HTTP 500"));
    assert_eq!(
        bench.account(),
        None,
        "nothing is admitted on the account margin until a read lands"
    );

    tokio::time::sleep(RETRY_AFTER - Duration::from_millis(100)).await;
    assert_eq!(bench.calls(), 1, "a failed read waits out the interval");
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(
        bench.calls(),
        2,
        "no box finishes while nothing is admitted, so only the retry can read again"
    );
    tokio::time::sleep(RETRY_AFTER).await;
    assert_eq!(bench.calls(), 3);
    assert_eq!(bench.account(), Some(Money::from_rupees(98_000)));
    assert_eq!(bench.failure(), None);

    tokio::time::sleep(RETRY_AFTER * 4).await;
    assert_eq!(
        bench.calls(),
        3,
        "a read that landed is not repeated within the minute while nothing moves"
    );
}

#[tokio::test(start_paused = true)]
async fn the_account_is_read_again_every_minute_while_nothing_moves() {
    let bench = Bench::start(
        standing(0, 45_000, false),
        vec![answered(53_000), answered(50_000)],
    );
    settle().await;
    assert_eq!(bench.calls(), 1);
    assert_eq!(bench.account(), Some(Money::from_rupees(98_000)));

    tokio::time::sleep(REFRESH_EVERY - Duration::from_secs(1)).await;
    assert_eq!(bench.calls(), 1, "a minute has not passed");
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert_eq!(bench.calls(), 2);
    assert_eq!(
        bench.account(),
        Some(Money::from_rupees(95_000)),
        "the account fell by 3,000 with no box finishing (a manual trade, a transfer or charges), \
         and the minute's read carries it into the headroom"
    );
}

#[tokio::test(start_paused = true)]
async fn a_live_box_that_opened_is_read_once_it_settles() {
    let bench = Bench::start(
        standing(0, 0, false),
        vec![answered(98_000), answered(51_000)],
    );
    settle().await;
    assert_eq!(bench.calls(), 1);

    bench.publish(standing(0, 45_000, true));
    settle().await;
    assert_eq!(bench.calls(), 1, "the box is still entering");
    let mut opened = standing(0, 45_000, false);
    opened.matched_updates = 4;
    bench.publish(opened);
    settle().await;
    assert_eq!(
        bench.calls(),
        2,
        "the box opened, so Dhan's figure replaces the exact margin the book reserved for it"
    );
    assert_eq!(
        bench.account(),
        Some(Money::from_rupees(96_000)),
        "Dhan blocked 47,000 against the book's 45,000: the 2,000 shows at once, not at the next \
         box to finish"
    );
}

#[tokio::test(start_paused = true)]
async fn the_read_waits_while_a_live_box_is_mid_way_and_lands_once_it_settles() {
    let bench = Bench::start(
        standing(0, 45_000, true),
        vec![answered(53_000), answered(61_000)],
    );
    settle().await;
    assert_eq!(
        bench.calls(),
        0,
        "Dhan's figure would carry part of the box while the book counts all of its margin"
    );
    bench.publish(standing(0, 45_000, false));
    settle().await;
    assert_eq!(bench.calls(), 1);
    assert_eq!(bench.account(), Some(Money::from_rupees(98_000)));

    let mut finished_while_another_enters = standing(1, 45_000, true);
    finished_while_another_enters.matched_updates = 9;
    bench.publish(finished_while_another_enters.clone());
    settle().await;
    assert_eq!(
        bench.calls(),
        1,
        "a box finished while another is part-way in: the read waits for it"
    );
    bench.publish(Exposure {
        live_mid_way: false,
        ..finished_while_another_enters
    });
    settle().await;
    assert_eq!(bench.calls(), 2);
    assert_eq!(bench.account(), Some(Money::from_rupees(106_000)));
}

#[tokio::test(start_paused = true)]
async fn a_read_answered_while_a_box_moved_is_taken_again() {
    let opened = standing(0, 45_000, false);
    let bench = Bench::start(
        standing(0, 0, false),
        vec![
            Reply {
                answer: Ok(broker(53_000)),
                meanwhile: Some(opened),
            },
            answered(53_000),
        ],
    );
    settle().await;
    assert_eq!(bench.calls(), 2);
    assert_eq!(
        bench.account(),
        Some(Money::from_rupees(98_000)),
        "Dhan already counted the box that opened during the first read, which held nothing \
         when it was asked: taken as it was, the account would read ₹45,000 short"
    );
}
