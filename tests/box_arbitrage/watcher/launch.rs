use std::sync::Arc;
use std::time::Duration;

use super::Running;

#[tokio::test]
async fn replacing_a_launch_stops_every_task_it_started_not_only_the_watcher() {
    let held = Arc::new(());
    let spawn_forever = |held: Arc<()>| {
        tokio::spawn(async move {
            let _held = held;
            std::future::pending::<()>().await;
        })
    };
    let running = Running {
        tasks: vec![
            spawn_forever(Arc::clone(&held)),
            spawn_forever(Arc::clone(&held)),
            spawn_forever(Arc::clone(&held)),
        ],
    };
    tokio::task::yield_now().await;
    assert_eq!(Arc::strong_count(&held), 4);

    let mut evaluation = Some(running);
    drop(evaluation.take());
    tokio::time::sleep(Duration::from_millis(10)).await;

    assert_eq!(
        Arc::strong_count(&held),
        1,
        "a margin rotation left running after a profile apply keeps spending the order bucket"
    );
}
