//! What a sign-out leaves behind when a refresh of the same account runs or
//! waits, that it waits for neither, and that a reconnect waiting for a sync
//! holds no sign-out up. A held call lane stops each at its next request, and
//! `biased` joins fix the order they queue in.
use super::*;
use ensemblr_protocol::TrackerProblem;

/// Signs `account` out through the public integration request on `shared`.
async fn sign_out(shared: &Arc<Shared>, account: KaneoAccountId) {
    handle(shared, R::KaneoSignOut { account }).await.unwrap();
}

/// Asserts that `shared` holds neither the record of `account`, its source nor
/// its cached projects.
fn assert_gone(shared: &Shared, account: KaneoAccountId) {
    assert_eq!(accounts::all(shared).len(), 0);
    assert_eq!(
        cache::source(shared, account).unwrap(),
        (None, None, None),
        "the source row is back"
    );
    assert_eq!(cache::tables(shared, account).unwrap().projects.len(), 0);
}

/// Waits until a connect queues on the sync lane `lane`, seen as a holder
/// beside the lane map and the caller.
async fn queued_on(lane: &Arc<tokio::sync::Mutex<sync::Progress>>) {
    while Arc::strong_count(lane) < 3 {
        tokio::task::yield_now().await;
    }
}

#[tokio::test]
async fn a_reconnect_waiting_for_a_sync_holds_up_no_other_sign_out() {
    let (first, second) = (fake().await, fake().await);
    let fixture = Fixture::with_config(|_| {}).await;
    let shared = &fixture.shared;
    let account = connect(shared, &first).await;
    let other = connect(shared, &second).await;
    let lane = sync::lane(shared, account);
    let held = lane.lock().await;
    let (reconnected, ()) = tokio::time::timeout(
        std::time::Duration::from_secs(5),
        Box::pin(async {
            tokio::join!(Box::pin(connect(shared, &first)), async {
                queued_on(&lane).await;
                sign_out(shared, other).await;
                drop(held);
            })
        }),
    )
    .await
    .expect("the sign-out waited for the sync");
    assert_eq!(reconnected, account);
}

#[tokio::test]
async fn a_reconnect_starts_over_when_its_account_is_signed_out_while_it_waits() {
    let fake = fake().await;
    let fixture = Fixture::with_config(|_| {}).await;
    let shared = &fixture.shared;
    let account = connect(shared, &fake).await;
    let lane = sync::lane(shared, account);
    let held = lane.lock().await;
    let (reconnected, ()) = tokio::time::timeout(
        std::time::Duration::from_secs(5),
        Box::pin(async {
            tokio::join!(Box::pin(connect(shared, &fake)), async {
                queued_on(&lane).await;
                sign_out(shared, account).await;
                drop(held);
            })
        }),
    )
    .await
    .expect("the sign-out waited for the sync");
    assert_ne!(reconnected, account);
    assert_eq!(accounts::all(shared).len(), 1);
}

#[tokio::test]
async fn a_sign_out_during_a_sync_leaves_nothing_behind() {
    let fake = fake().await;
    let fixture = Fixture::with_config(|_| {}).await;
    let shared = &fixture.shared;
    let account = connect(shared, &fake).await;
    let calls = call::lane(shared, account).lock_owned().await;
    let (synced, (), ()) = tokio::join!(
        biased;
        sync::refresh(shared, account, true),
        sign_out(shared, account),
        async { drop(calls) },
    );
    assert!(synced.is_err());
    assert_gone(shared, account);
}

#[tokio::test]
async fn a_sign_out_waits_for_no_sync_and_the_sync_then_writes_nothing() {
    let fake = fake().await;
    let fixture = Fixture::with_config(|_| {}).await;
    let shared = &fixture.shared;
    let account = connect(shared, &fake).await;
    let lane = sync::lane(shared, account);
    let held = lane.lock().await;
    tokio::time::timeout(std::time::Duration::from_secs(5), sign_out(shared, account))
        .await
        .expect("the sign-out waited for the sync");
    cache::put_source(shared, account, None).unwrap();
    cache::put_source(shared, account, Some(TrackerProblem::ReconnectRequired)).unwrap();
    drop(held);
    assert_gone(shared, account);
}

#[tokio::test]
async fn a_board_that_always_names_another_page_and_sends_none_ends() {
    let fake = fake().await;
    fake.set(
        "/task/tasks/project",
        json!({
            "data":{"id":"project","name":"Project","slug":"KAN","workspaceId":"org","columns":[],"plannedTasks":[],"archivedTasks":[]},
            "pagination":{"total":0,"page":1,"pageSize":100,"totalPages":4_294_967_296_u64,"relatedPage":1,"relatedPageSize":100,"relatedTotalPages":4_294_967_296_u64}
        }),
    );
    let fixture = Fixture::with_config(|_| {}).await;
    let shared = &fixture.shared;
    let account = connect(shared, &fake).await;
    tokio::time::timeout(
        std::time::Duration::from_secs(5),
        sync::refresh(shared, account, true),
    )
    .await
    .expect("the sync never ended")
    .unwrap();
}

#[tokio::test]
async fn a_refresh_queued_behind_a_sign_out_writes_and_asks_nothing() {
    let fake = fake().await;
    let fixture = Fixture::with_config(|_| {}).await;
    let shared = &fixture.shared;
    let account = connect(shared, &fake).await;
    let asked = fake.requests().len();
    let calls = call::lane(shared, account).lock_owned().await;
    let ((), synced, ()) = tokio::join!(
        biased;
        sign_out(shared, account),
        sync::refresh(shared, account, true),
        async { drop(calls) },
    );
    assert_eq!(
        synced,
        Err(problem::shared_failure(TrackerProblem::ReconnectRequired))
    );
    assert_eq!(fake.requests().len(), asked);
    assert_gone(shared, account);
}

#[tokio::test]
async fn a_record_write_after_a_sign_out_brings_no_account_back() {
    let fake = fake().await;
    let fixture = Fixture::with_config(|_| {}).await;
    let shared = &fixture.shared;
    let account = connect(shared, &fake).await;
    let row = accounts::get(shared, account).unwrap();
    sign_out(shared, account).await;
    accounts::update(shared, &row).unwrap();
    assert_gone(shared, account);
}
