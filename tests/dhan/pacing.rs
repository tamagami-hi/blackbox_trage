use super::*;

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

#[test]
fn a_window_must_leave_the_critical_class_room_that_background_cannot_take() {
    assert!(Window::new(10, None, None, None, 9).is_some());
    assert!(
        Window::new(10, None, None, None, 10).is_none(),
        "background equal to the ceiling leaves an order nothing reserved"
    );
    assert!(Window::new(10, None, None, None, 11).is_none());
    assert!(Window::new(0, None, None, None, 0).is_none());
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
