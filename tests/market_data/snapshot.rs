use super::*;

fn pooled() -> SnapshotPool {
    SnapshotPool::new()
}

#[test]
fn a_taken_buffer_is_counted_as_an_allocation_until_one_is_reclaimed() {
    let pool = pooled();
    assert_eq!(pool.allocations(), 0);
    assert_eq!(pool.idle_buffers(), 0);

    let first = pool.take();
    assert_eq!(pool.allocations(), 1);

    pool.reclaim(Arc::new(first));
    assert_eq!(pool.reclamations(), 1);
    assert_eq!(pool.idle_buffers(), 1);

    let recycled = pool.take();
    assert_eq!(
        pool.allocations(),
        1,
        "the second take must reuse the idle buffer rather than allocate"
    );
    assert_eq!(pool.idle_buffers(), 0);
    drop(recycled);
}

#[test]
fn a_buffer_a_reader_still_holds_is_never_returned_to_the_pool() {
    let pool = pooled();
    let published = Arc::new(pool.take());
    let reader = Arc::clone(&published);

    pool.reclaim(published);

    assert_eq!(
        pool.idle_buffers(),
        0,
        "the outstanding reader means the buffer is still in use"
    );
    assert_eq!(pool.reclamations(), 0);
    drop(reader);
}

#[test]
fn the_pool_stops_growing_at_its_bound() {
    let pool = pooled();
    for _ in 0..POOLED_BUFFERS + 4 {
        pool.reclaim(Arc::new(EvaluationSnapshot::empty()));
    }
    assert_eq!(pool.idle_buffers(), POOLED_BUFFERS);
}

#[test]
fn a_recycled_buffer_keeps_its_capacity_so_capture_does_not_reallocate() {
    let pool = pooled();
    let mut buffer = pool.take();
    buffer.contracts.reserve(512);
    let capacity = buffer.contracts.capacity();
    assert!(capacity >= 512);

    pool.reclaim(Arc::new(buffer));
    let recycled = pool.take();
    assert_eq!(
        recycled.contracts.capacity(),
        capacity,
        "reclaiming must not drop the allocation the pool exists to keep"
    );
}

#[test]
fn a_capture_held_back_by_the_floor_is_owed_and_says_when_it_falls_due() {
    use std::collections::BTreeMap;
    use std::time::{Duration, Instant};

    let (mut market, _) = crate::market_data::MarketState::build(
        &BTreeMap::new(),
        &BTreeMap::new(),
        &BTreeMap::new(),
        5,
        &[],
    );
    let floor = Duration::from_millis(40);
    let (mut publisher, _receiver) = SnapshotPublisher::new(floor.as_micros() as u64);
    let since = Instant::now();

    assert!(
        publisher.capture(&mut market, since),
        "the first capture is never held"
    );
    assert_eq!(
        publisher.held_back_for(0),
        None,
        "nothing is owed after a capture"
    );

    assert!(
        !publisher.capture(&mut market, since),
        "a frame inside the floor is held back"
    );
    let owed = publisher
        .held_back_for(crate::market::clock::elapsed_us(since))
        .expect("the held-back frame is owed a capture, not forgotten until the next frame");
    assert!(owed <= floor, "{owed:?}");

    std::thread::sleep(owed);
    assert!(
        publisher.capture(&mut market, since),
        "the owed capture goes out on time"
    );
    assert_eq!(
        publisher.held_back_for(crate::market::clock::elapsed_us(since)),
        None
    );
}
