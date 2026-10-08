use super::*;

use crate::dhan::meters::Window;
use crate::metrics::limits::{NON_TRADING_PER_SECOND, QUOTE_GUARD_MILLIS};

fn ceilings() -> Ceilings {
    Ceilings::documented().expect("the documented ceilings are consistent")
}

fn started(ceilings: Ceilings) -> Pacer {
    let (pacer, scheduler) = Pacer::new(ceilings);
    drop(tokio::spawn(run(scheduler)));
    pacer
}

async fn grants(pacer: &Pacer, bucket: Bucket, priority: Priority, count: usize) -> Vec<Instant> {
    let mut at = Vec::with_capacity(count);
    for _ in 0..count {
        assert!(
            pacer.permit(bucket, priority).await,
            "the pacer refused a permit it should have granted"
        );
        at.push(Instant::now());
    }
    at
}

fn busiest_second(grants: &[Instant]) -> usize {
    grants
        .iter()
        .map(|from| {
            grants
                .iter()
                .filter(|at| **at >= *from && at.duration_since(*from) < Duration::from_secs(1))
                .count()
        })
        .max()
        .unwrap_or(0)
}

#[tokio::test(start_paused = true)]
async fn an_instant_consumer_cannot_push_a_bucket_past_its_per_second_ceiling() {
    let pacer = started(ceilings());
    let at = grants(&pacer, Bucket::Order, Priority::Critical, 35).await;

    assert_eq!(at.len(), 35);
    assert!(
        busiest_second(&at) <= 10,
        "a one-second window saw {} grants against a ceiling of 10",
        busiest_second(&at)
    );
}

#[tokio::test(start_paused = true)]
async fn the_quote_bucket_is_paced_at_one_a_second_not_at_the_order_rate() {
    let pacer = started(ceilings());
    let at = grants(&pacer, Bucket::Quote, Priority::Critical, 4).await;

    assert!(
        busiest_second(&at) <= 1,
        "the quote bucket allowed {} in a second",
        busiest_second(&at)
    );
    let span = at
        .last()
        .zip(at.first())
        .map(|(last, first)| last.duration_since(*first))
        .unwrap_or_default();
    assert!(
        span >= Duration::from_secs(3),
        "four quote calls at 1/s cannot finish in {span:?}"
    );
}

#[tokio::test(start_paused = true)]
async fn an_order_is_served_before_background_work_that_was_already_queued() {
    let pacer = started(ceilings());
    let ((), first_background) = tokio::join!(
        async {
            for _ in 0..12 {
                let _taken = pacer.permit(Bucket::Order, Priority::Background).await;
            }
        },
        async {
            tokio::time::sleep(Duration::from_millis(1)).await;
            let asked = Instant::now();
            assert!(pacer.permit(Bucket::Order, Priority::Critical).await);
            Instant::now().duration_since(asked)
        }
    );
    assert!(
        first_background < Duration::from_secs(1),
        "an order waited {first_background:?} behind background work; the reserved capacity did \
         not hold"
    );
}

#[tokio::test(start_paused = true)]
async fn background_work_cannot_spend_the_capacity_reserved_for_orders() {
    let pacer = started(ceilings());
    let at = grants(&pacer, Bucket::Order, Priority::Background, 20).await;

    assert!(
        busiest_second(&at) <= 5,
        "background took {} order tokens in a second against a sub-cap of 5",
        busiest_second(&at)
    );
}

#[tokio::test(start_paused = true)]
async fn the_minute_window_binds_once_the_second_window_no_longer_does() {
    let ceilings = Ceilings::with_order_window(
        Window::new(10, Some(12), None, None, 5).expect("a consistent window"),
    );
    let pacer = started(ceilings);
    let at = grants(&pacer, Bucket::Order, Priority::Critical, 14).await;

    let span = at
        .last()
        .zip(at.first())
        .map(|(last, first)| last.duration_since(*first))
        .unwrap_or_default();
    assert!(
        span >= Duration::from_secs(60),
        "a 12-a-minute ceiling cannot pass 14 calls in {span:?}"
    );
}

#[tokio::test(start_paused = true)]
async fn margin_calls_spend_the_non_trading_budget_and_never_the_order_day() {
    assert_eq!(
        Bucket::of_margin_calculator(),
        Bucket::NonTrading,
        "a margin sweep metered as orders would spend the 7,000 orders a day the executioner needs"
    );
    assert!(
        Bucket::margin_bucket_evidence().ends_with("-unverified"),
        "the category comes from Dhan's support summary, not a page read here, so the label must say so"
    );
}

#[tokio::test(start_paused = true)]
async fn a_dropped_scheduler_answers_nothing_rather_than_hanging_a_caller() {
    let (pacer, scheduler) = Pacer::new(ceilings());
    drop(scheduler);
    assert!(!pacer.permit(Bucket::Order, Priority::Critical).await);
}

#[tokio::test(start_paused = true)]
async fn background_calls_count_against_the_category_total_not_only_their_own_share() {
    let pacer = started(ceilings());
    let ceiling = NON_TRADING_PER_SECOND as usize;

    let critical = grants(&pacer, Bucket::NonTrading, Priority::Critical, ceiling).await;
    let background = grants(&pacer, Bucket::NonTrading, Priority::Background, 8).await;

    let mut all = critical.clone();
    all.extend(background.iter().copied());
    all.sort_unstable();
    assert_eq!(all.len(), ceiling + 8);
    assert!(
        busiest_second(&all) <= ceiling,
        "a one-second window saw {} non-trading calls against a ceiling of {ceiling}; a \
         background ticket must pass the category's total, not only its own share",
        busiest_second(&all)
    );

    let saturated = critical.first().copied().expect("the ceiling was reached");
    assert!(
        background
            .iter()
            .all(|at| at.duration_since(saturated) >= Duration::from_secs(1)),
        "background work had to wait for the second the critical calls filled to roll over"
    );
}

#[tokio::test(start_paused = true)]
async fn the_capacity_reserved_for_critical_calls_is_unchanged() {
    let pacer = started(ceilings());
    let at = grants(&pacer, Bucket::NonTrading, Priority::Critical, 40).await;

    assert_eq!(
        busiest_second(&at),
        NON_TRADING_PER_SECOND as usize,
        "critical calls alone must still reach the whole ceiling"
    );
}

#[tokio::test(start_paused = true)]
async fn a_category_that_reserves_no_background_share_refuses_one_at_once() {
    let pacer = started(ceilings());

    let asked = Instant::now();
    assert!(
        !pacer.permit(Bucket::Quote, Priority::Background).await,
        "a background quote must be refused, not granted one a second"
    );
    assert!(
        Instant::now().duration_since(asked) < Duration::from_millis(5),
        "the refusal must be immediate rather than a wait that never ends"
    );
    assert!(
        pacer.permit(Bucket::Quote, Priority::Critical).await,
        "a critical quote on the same category is unaffected"
    );
}

#[tokio::test(start_paused = true)]
async fn quote_calls_are_spaced_by_the_guard_so_dhan_never_sees_two_inside_a_second() {
    let pacer = started(ceilings());
    let at = grants(&pacer, Bucket::Quote, Priority::Critical, 5).await;

    let spacing = Duration::from_millis(1_000 + QUOTE_GUARD_MILLIS);
    for pair in at.windows(2) {
        let gap = pair[1].duration_since(pair[0]);
        assert!(
            gap >= spacing,
            "two quote calls {gap:?} apart; Dhan saw calls up to 110 ms closer than we sent \
             them, so the window carries a {QUOTE_GUARD_MILLIS} ms guard"
        );
    }
    let span = at
        .last()
        .zip(at.first())
        .map(|(last, first)| last.duration_since(*first))
        .unwrap_or_default();
    assert!(
        span >= spacing * 4,
        "five guarded quote calls cannot finish in {span:?}"
    );
}

#[tokio::test(start_paused = true)]
async fn the_quote_guard_does_not_leak_into_another_category() {
    let pacer = started(ceilings());
    let at = grants(&pacer, Bucket::Order, Priority::Critical, 10).await;

    let span = at
        .last()
        .zip(at.first())
        .map(|(last, first)| last.duration_since(*first))
        .unwrap_or_default();
    assert!(
        span < Duration::from_secs(1),
        "ten order legs took {span:?}; the guard belongs to the quote category alone"
    );
    assert_eq!(busiest_second(&at), 10);
}

#[tokio::test(start_paused = true)]
async fn a_throttle_pauses_its_own_category_and_leaves_the_others_alone() {
    let pacer = started(ceilings());
    assert!(pacer.permit(Bucket::Quote, Priority::Critical).await);
    let reported = Instant::now();
    pacer.note_throttled(Bucket::Quote).await;

    let order = tokio::spawn({
        let pacer = pacer.clone();
        async move {
            tokio::time::sleep(Duration::from_millis(10)).await;
            assert!(pacer.permit(Bucket::Order, Priority::Critical).await);
            Instant::now()
        }
    });
    assert!(pacer.permit(Bucket::Quote, Priority::Critical).await);
    let quoted = Instant::now();
    let ordered = order.await.expect("the order task finishes");

    assert!(
        quoted.duration_since(reported) >= pause(),
        "the quote category must go quiet for the whole pause, not {:?}",
        quoted.duration_since(reported)
    );
    assert!(
        ordered.duration_since(reported) < Duration::from_millis(100),
        "an order waited {:?} for a pause that is not its category's",
        ordered.duration_since(reported)
    );
}

#[tokio::test(start_paused = true)]
async fn a_second_throttle_extends_the_pause_from_the_newer_report() {
    let pacer = started(ceilings());
    pacer.note_throttled(Bucket::NonTrading).await;
    let first = Instant::now();
    tokio::time::sleep(Duration::from_secs(3)).await;
    pacer.note_throttled(Bucket::NonTrading).await;
    let second = Instant::now();

    assert!(pacer.permit(Bucket::NonTrading, Priority::Critical).await);
    let granted = Instant::now();

    assert!(
        granted.duration_since(second) >= pause(),
        "the newer report restarts the pause; it was served {:?} after it",
        granted.duration_since(second)
    );
    assert!(
        granted.duration_since(first) >= pause() + Duration::from_secs(3),
        "the pause must not expire on the first report's clock"
    );
}

#[tokio::test(start_paused = true)]
async fn a_bounded_permit_gives_up_on_a_pause_and_takes_a_grant_that_arrives_in_time() {
    let pacer = started(ceilings());
    pacer.note_throttled(Bucket::Quote).await;

    let asked = Instant::now();
    assert!(
        !pacer
            .permit_within(Bucket::Quote, Priority::Critical, Duration::from_secs(2))
            .await,
        "a pause of five seconds outlasts a two-second wait, so the caller is let go"
    );
    let gave_up = Instant::now().duration_since(asked);
    assert!(
        gave_up >= Duration::from_secs(2) && gave_up < Duration::from_secs(3),
        "the caller waited {gave_up:?} rather than its two seconds"
    );

    tokio::time::sleep(pause()).await;
    assert!(
        pacer
            .permit_within(Bucket::Quote, Priority::Critical, Duration::from_secs(2))
            .await,
        "once the pause has passed the same bounded wait is served"
    );
}

#[tokio::test(start_paused = true)]
async fn a_throttle_on_a_category_that_does_not_pause_is_counted_and_nothing_else() {
    let pacer = started(ceilings());
    pacer.note_throttled(Bucket::Order).await;

    let asked = Instant::now();
    assert!(pacer.permit(Bucket::Order, Priority::Critical).await);
    assert!(
        Instant::now().duration_since(asked) < Duration::from_millis(100),
        "orders are the executioner's and are not paused in this build"
    );
}

#[tokio::test(start_paused = true)]
async fn a_spare_quote_waits_behind_an_order_confirmation_queued_after_it() {
    let pacer = started(ceilings());
    assert!(pacer.permit(Bucket::Quote, Priority::Critical).await);

    let spare = tokio::spawn({
        let pacer = pacer.clone();
        async move {
            assert!(pacer.permit(Bucket::Quote, Priority::Spare).await);
            Instant::now()
        }
    });
    tokio::time::sleep(Duration::from_millis(10)).await;
    let confirmation = tokio::spawn({
        let pacer = pacer.clone();
        async move {
            assert!(pacer.permit(Bucket::Quote, Priority::Critical).await);
            Instant::now()
        }
    });

    let confirmed_at = confirmation.await.expect("the confirmation is granted");
    let spare_at = spare.await.expect("the spare call is granted");
    assert!(
        confirmed_at < spare_at,
        "the selector's own spot call goes below order confirmations: queued first, it is still \
         served after the confirmation that came 10 ms later"
    );
    assert!(
        spare_at.duration_since(confirmed_at) >= Duration::from_millis(1_000 + QUOTE_GUARD_MILLIS),
        "it takes the next free quote window rather than a share of its own"
    );
}

#[tokio::test(start_paused = true)]
async fn margin_sense_may_take_eight_non_trading_calls_a_second_and_no_more() {
    let pacer = started(ceilings());

    let background = grants(&pacer, Bucket::NonTrading, Priority::Background, 17).await;

    assert_eq!(
        busiest_second(&background),
        8,
        "8 of the 20 go to background work, the share that drew no 429 before 2026-10-01; 16 \
         drew 21 in 15 minutes"
    );
}

#[tokio::test(start_paused = true)]
async fn background_calls_are_spread_across_the_second_never_sent_as_a_burst() {
    let pacer = started(ceilings());

    let background = grants(&pacer, Bucket::NonTrading, Priority::Background, 8).await;

    for pair in background.windows(2) {
        assert!(
            pair[1].duration_since(pair[0]) >= Duration::from_millis(125),
            "each background call waits an eighth of a second after the last"
        );
    }
}

#[tokio::test(start_paused = true)]
async fn the_spacing_never_delays_a_critical_call() {
    let pacer = started(ceilings());
    let began = Instant::now();

    drop(grants(&pacer, Bucket::NonTrading, Priority::Background, 1).await);
    let critical = grants(&pacer, Bucket::NonTrading, Priority::Critical, 4).await;

    assert!(
        critical
            .iter()
            .all(|at| at.duration_since(began) < Duration::from_millis(1)),
        "an exact margin goes at once, whatever background work just went"
    );
}

const BOTH_QUOTES: Choice = Choice::either(Bucket::Quote, Bucket::HelperQuote);
const BOTH_MARGINS: Choice = Choice::either(Bucket::NonTrading, Bucket::HelperNonTrading);

fn taken_by(taken: &[(Bucket, Instant)], bucket: Bucket) -> Vec<Instant> {
    taken
        .iter()
        .filter(|(held, _)| *held == bucket)
        .map(|(_, at)| *at)
        .collect()
}

async fn take(
    pacer: &Pacer,
    choice: Choice,
    priority: Priority,
    count: usize,
) -> Vec<(Bucket, Instant)> {
    let mut taken = Vec::with_capacity(count);
    for _ in 0..count {
        let bucket = pacer
            .permit_any(choice, priority)
            .await
            .expect("the pacer refused a permit it should have granted");
        taken.push((bucket, Instant::now()));
    }
    taken
}

#[tokio::test(start_paused = true)]
async fn a_call_either_account_may_make_goes_from_the_one_dhan_has_not_paused() {
    let pacer = started(ceilings());
    pacer.note_throttled(Bucket::Quote).await;
    let asked = Instant::now();

    let granted = pacer
        .permit_any_within(BOTH_QUOTES, Priority::Critical, Duration::from_secs(2))
        .await;

    assert_eq!(
        granted,
        Some(Bucket::HelperQuote),
        "the trading account's quotes are paused, so the helper's window serves the call"
    );
    assert!(
        Instant::now().duration_since(asked) < Duration::from_millis(1),
        "a free account answers at once rather than after the other's pause"
    );
}

#[tokio::test(start_paused = true)]
async fn two_accounts_take_turns_and_double_the_quote_rate_without_either_passing_its_window() {
    let pacer = started(ceilings());

    let taken = take(&pacer, BOTH_QUOTES, Priority::Critical, 6).await;

    let order: Vec<Bucket> = taken.iter().map(|(bucket, _)| *bucket).collect();
    assert_eq!(
        order,
        [
            Bucket::Quote,
            Bucket::HelperQuote,
            Bucket::Quote,
            Bucket::HelperQuote,
            Bucket::Quote,
            Bucket::HelperQuote
        ],
        "the account used least recently takes the next call"
    );
    for bucket in [Bucket::Quote, Bucket::HelperQuote] {
        for pair in taken_by(&taken, bucket).windows(2) {
            assert!(
                pair[1].duration_since(pair[0])
                    >= Duration::from_millis(1_000 + QUOTE_GUARD_MILLIS),
                "{} took two quotes inside its own 1.2 s window",
                bucket.label()
            );
        }
    }
    let span = taken[5].1.duration_since(taken[0].1);
    assert!(
        span <= Duration::from_millis(2 * (1_000 + QUOTE_GUARD_MILLIS)),
        "six quotes across two accounts took {span:?}; one account alone needs 6 s"
    );
}

#[tokio::test(start_paused = true)]
async fn margin_sense_spends_eight_a_second_on_each_account_and_sixteen_together() {
    let pacer = started(ceilings());

    let taken = take(&pacer, BOTH_MARGINS, Priority::Background, 16).await;

    for bucket in [Bucket::NonTrading, Bucket::HelperNonTrading] {
        assert_eq!(
            busiest_second(&taken_by(&taken, bucket)),
            8,
            "{} keeps its own background share",
            bucket.label()
        );
    }
    let span = taken[15].1.duration_since(taken[0].1);
    assert!(
        span < Duration::from_secs(1),
        "sixteen estimates across two accounts fit in one second, not {span:?}"
    );
}

#[tokio::test(start_paused = true)]
async fn a_paused_helper_leaves_margin_sense_on_the_trading_accounts_share_alone() {
    let pacer = started(ceilings());
    pacer.note_throttled(Bucket::HelperNonTrading).await;

    let taken = take(&pacer, BOTH_MARGINS, Priority::Background, 9).await;

    assert!(
        taken
            .iter()
            .all(|(bucket, _)| *bucket == Bucket::NonTrading),
        "no estimate goes to a paused helper"
    );
    assert_eq!(busiest_second(&taken_by(&taken, Bucket::NonTrading)), 8);
}

#[tokio::test(start_paused = true)]
async fn a_background_call_is_refused_at_once_when_neither_account_reserves_a_share() {
    let pacer = started(ceilings());

    assert_eq!(
        pacer.permit_any(BOTH_QUOTES, Priority::Background).await,
        None
    );
}

fn asking(
    pacer: &Pacer,
    choice: Choice,
    priority: Priority,
) -> tokio::task::JoinHandle<Option<Bucket>> {
    let pacer = pacer.clone();
    tokio::spawn(async move { pacer.permit_any(choice, priority).await })
}

async fn settle() {
    tokio::time::sleep(Duration::from_millis(50)).await;
}

#[tokio::test(start_paused = true)]
async fn a_halted_pacer_serves_nothing_and_every_caller_waits_for_it_to_open() {
    let pacer = started(ceilings());
    pacer.stand(Stand::Halted);
    let asked = [
        asking(&pacer, Choice::of(Bucket::Order), Priority::Critical),
        asking(&pacer, Choice::of(Bucket::Quote), Priority::Critical),
        asking(&pacer, Choice::of(Bucket::NonTrading), Priority::Critical),
        asking(&pacer, Choice::of(Bucket::NonTrading), Priority::Background),
        asking(&pacer, Choice::of(Bucket::Data), Priority::Critical),
    ];

    tokio::time::sleep(Duration::from_secs(30)).await;
    assert!(
        asked.iter().all(|call| !call.is_finished()),
        "a halted pacer let a call to Dhan through"
    );

    pacer.stand(Stand::Open);
    settle().await;
    assert!(
        asked.iter().all(|call| call.is_finished()),
        "the calls that waited were not served once the pacer opened"
    );
}

#[tokio::test(start_paused = true)]
async fn a_draining_pacer_serves_orders_and_critical_quotes_and_holds_everything_else() {
    let pacer = started(ceilings());
    pacer.stand(Stand::Draining);

    let order = asking(&pacer, Choice::of(Bucket::Order), Priority::Critical);
    let quote = asking(&pacer, BOTH_QUOTES, Priority::Critical);
    settle().await;
    assert_eq!(order.await.expect("the order call"), Some(Bucket::Order));
    assert_eq!(
        quote.await.expect("the quote call"),
        Some(Bucket::Quote),
        "a drain prices its exits on the trading account's quote window only"
    );

    let held = [
        asking(&pacer, Choice::of(Bucket::NonTrading), Priority::Critical),
        asking(&pacer, BOTH_MARGINS, Priority::Background),
        asking(&pacer, Choice::of(Bucket::Quote), Priority::Spare),
        asking(
            &pacer,
            Choice::of(Bucket::HelperNonTrading),
            Priority::Critical,
        ),
        asking(&pacer, Choice::of(Bucket::HelperQuote), Priority::Critical),
        asking(&pacer, Choice::of(Bucket::Data), Priority::Critical),
    ];
    tokio::time::sleep(Duration::from_secs(30)).await;
    assert_eq!(
        held.iter().filter(|call| call.is_finished()).count(),
        0,
        "a drain let through a call that is not an order or a critical quote"
    );

    pacer.stand(Stand::Open);
    settle().await;
    tokio::time::sleep(Duration::from_secs(5)).await;
    assert!(
        held.iter().all(|call| call.is_finished()),
        "the held calls were not served once the kill switch lifted"
    );
}

#[tokio::test(start_paused = true)]
async fn a_caller_that_gave_up_while_halted_is_not_served_in_its_place_when_the_pacer_opens() {
    let pacer = started(ceilings());
    pacer.stand(Stand::Halted);
    assert!(
        !pacer
            .permit_within(Bucket::Order, Priority::Critical, Duration::from_secs(1))
            .await,
        "a halted pacer granted a bounded wait"
    );

    pacer.stand(Stand::Open);
    let opened = Instant::now();
    assert!(pacer.permit(Bucket::Order, Priority::Critical).await);
    assert!(
        Instant::now().duration_since(opened) < Duration::from_millis(1),
        "a ticket nobody was waiting for took the order window"
    );
}
