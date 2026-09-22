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
