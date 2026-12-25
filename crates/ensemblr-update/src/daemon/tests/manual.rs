//! The check the user asks for: it waits for the worker's next check and
//! answers with what that check found.

use super::*;

#[tokio::test]
async fn a_check_the_user_asks_for_answers_once_the_worker_has_checked() {
    use crate::test_support::{Reply, Stub};

    let server = Stub::start();
    server.route(
        "/repos/o/r/releases?per_page=30",
        Reply::ok(r#"[{"tag_name":"v0.2.6","draft":false,"prerelease":false,"assets":[]}]"#),
    );
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("Ensemblr.AppImage");
    fs::write(&path, "old").unwrap();
    let config = Config::new(
        App::Ensemblr,
        CURRENT,
        Target::new(Platform::Linux, Arch::X64).unwrap(),
        &path,
        &folder.path().join("staging"),
    )
    .with_source(crate::Source::custom(&server.base, &server.base, "o/r"));
    let worker = Updates::with_installation(
        Some(launch::Installation::new(config, false)),
        true,
        UpdatePolicy::SelfUpdating,
    );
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
