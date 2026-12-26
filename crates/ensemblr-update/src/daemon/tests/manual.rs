//! The check the user asks for: it waits for the worker's next check and
//! answers with what that check found.

use super::*;

#[tokio::test]
async fn a_check_the_user_asks_for_answers_once_the_worker_has_checked() {
    use crate::test_support::Reply;

    let (_folder, server, worker) = up_to_date_worker();
    let (stop, stopping) = watch::channel(false);
    let task = worker.spawn(stopping).unwrap();
    let mut ended = worker.checks.subscribe();
    tokio::time::timeout(
        crate::test_support::PATIENCE,
        ended.wait_for(|(count, _)| *count >= 1),
    )
    .await
    .unwrap()
    .unwrap();
    assert_eq!(worker.snapshot().state, UpdateState::Idle);
    let fetched = server.seen().len();

    server.route("/repos/o/r/releases?per_page=30", Reply::status(500));
    let snapshot = tokio::time::timeout(crate::test_support::PATIENCE, worker.check_now())
        .await
        .unwrap();
    assert!(
        matches!(snapshot.state, UpdateState::Failed { .. }),
        "{snapshot:?}"
    );
    assert!(server.seen().len() > fetched);
    stop.send_replace(true);
    task.await.unwrap();
}

#[tokio::test]
async fn a_check_the_user_asks_for_answers_at_once_while_updates_are_off() {
    let (_folder, worker, _) = fixture(false);
    let snapshot = tokio::time::timeout(crate::test_support::PATIENCE, worker.check_now())
        .await
        .unwrap();
    assert!(!snapshot.automatic_updates);
    assert_eq!(worker.checks.borrow().0, 0);
}
