//! What a reconnect and a changed membership leave behind: the call budget, the
//! paused sync and the cached tasks.
use super::*;
use ensemblr_protocol::TrackerProblem;
use std::time::Duration;

/// Returns the organization `id` as the instance lists it.
fn organization(id: &str) -> serde_json::Value {
    json!({"id":id,"name":id,"slug":id,"createdAt":"x"})
}

/// Makes `fake` list the organizations `ids`, in that order.
fn listed(fake: &FakeKaneo, ids: &[&str]) {
    let organizations: Vec<_> = ids.iter().map(|id| organization(id)).collect();
    fake.set("/workspace", json!(organizations));
}

/// Returns a fake without rate headers, so that a budget set by a test stands.
async fn paced_fake() -> FakeKaneo {
    let fake = fake().await;
    fake.without_rate_headers();
    fake
}

/// Gives `fake` a second organization, `other`, with one project and one task.
fn second_organization(fake: &FakeKaneo) {
    listed(fake, &["org", "other"]);
    fake.set(
        "/project",
        json!([
            {"id":"project","workspaceId":"org","slug":"KAN","name":"First","createdAt":"x","position":0,"lastTaskNumber":1},
            {"id":"other-project","workspaceId":"other","slug":"OTHER","name":"Second","createdAt":"x","position":1,"lastTaskNumber":1}
        ]),
    );
    fake.set(
        "/column/other-project",
        json!([{"id":"other-todo","projectId":"other-project","name":"To do","slug":"to-do","position":0,"isFinal":false,"createdAt":"x","updatedAt":"x"}]),
    );
    fake.set(
        "/task/other-issue",
        json!({"id":"other-issue","projectId":"other-project","number":1,"title":"Other","status":"to-do","priority":"low","createdAt":"x"}),
    );
}

/// Leaves `account` in `shared` with `calls` requests before it has to wait.
async fn leave(shared: &Arc<Shared>, account: KaneoAccountId, calls: u32) {
    call::lane(shared, account).lock().await.observe(
        tokio::time::Instant::now(),
        left(calls),
        None,
    );
}

/// Moves both the daemon's clock and `fake`'s past one window.
async fn next_window(fake: &FakeKaneo) {
    tokio::time::advance(Duration::from_secs(61)).await;
    fake.advance(Duration::from_secs(61));
}

/// Reads the seeded issue through `account`'s lane in `shared`; returns its
/// failure.
async fn read(shared: &Arc<Shared>, account: KaneoAccountId) -> Result<(), Failure> {
    call::request::<serde_json::Value>(shared, account, "GET", "/task/issue", None)
        .await
        .map(|_| ())
}

/// Returns how many of `fake`'s requests are `request`.
fn count(fake: &FakeKaneo, request: &str) -> usize {
    fake.requests().iter().filter(|r| *r == request).count()
}

#[tokio::test(start_paused = true)]
async fn a_replaced_credential_does_not_inherit_the_old_budget() {
    let fake = paced_fake().await;
    let fixture = Fixture::with_config(|_| {}).await;
    let shared = &fixture.shared;
    let account = connect(shared, &fake).await;
    leave(shared, account, 0).await;
    assert!(read(shared, account).await.is_err());
    assert_eq!(connect_session(shared, &fake).await, account);
    read(shared, account).await.unwrap();
    for _ in 0..100 {
        read(shared, account).await.unwrap();
    }
    assert_eq!(connect(shared, &fake).await, account);
    read(shared, account).await.unwrap();
}

#[tokio::test(start_paused = true)]
async fn a_reconnect_discards_the_paused_sync_of_the_old_membership() {
    let fake = paced_fake().await;
    let fixture = Fixture::with_config(|_| {}).await;
    let shared = &fixture.shared;
    let account = connect(shared, &fake).await;
    leave(shared, account, 3).await;
    assert!(sync::refresh(shared, account, true).await.is_err());
    listed(&fake, &["other"]);
    fake.set(
        "/project",
        json!([{"id":"other-project","workspaceId":"other","slug":"OTHER","name":"Second","createdAt":"x","position":0,"lastTaskNumber":1}]),
    );
    assert_eq!(connect(shared, &fake).await, account);
    next_window(&fake).await;
    sync::refresh(shared, account, false).await.unwrap();
    let projects: Vec<_> = cache::tables(shared, account)
        .unwrap()
        .projects
        .into_iter()
        .map(|p| p.id)
        .collect();
    assert_eq!(projects, ["other-project"]);
    assert_eq!(count(&fake, "GET /workspace/other/members"), 1);
}

#[tokio::test(start_paused = true)]
async fn a_departed_organizations_cached_tasks_are_left_out_of_every_list() {
    let fake = paced_fake().await;
    second_organization(&fake);
    let fixture = Fixture::with_config(|_| {}).await;
    let shared = &fixture.shared;
    let account = connect(shared, &fake).await;
    sync::refresh(shared, account, true).await.unwrap();
    assert_eq!(backlog(shared).len(), 2);
    listed(&fake, &["other"]);
    next_window(&fake).await;
    leave(shared, account, 2).await;
    assert_eq!(
        sync::refresh(shared, account, true).await.unwrap_err(),
        problem::shared_failure(TrackerProblem::SyncPaused)
    );
    let listed = Implementation
        .issues(shared, &IssueFilter::default(), None, true)
        .await
        .unwrap();
    let titles: Vec<_> = listed.rows.iter().map(|r| r.title.as_str()).collect();
    assert_eq!(titles, ["Other"]);
    let backlog = backlog(shared);
    assert_eq!(backlog.len(), 1);
    assert_eq!(backlog[0].title, "Other");
}

#[tokio::test(start_paused = true)]
async fn a_reordered_membership_keeps_the_sync_cursor() {
    let fake = paced_fake().await;
    second_organization(&fake);
    listed(&fake, &["other", "org"]);
    let fixture = Fixture::with_config(|_| {}).await;
    let shared = &fixture.shared;
    let account = connect(shared, &fake).await;
    let stored = || {
        accounts::get(shared, account)
            .unwrap()
            .organizations
            .into_iter()
            .map(|o| o.id)
            .collect::<Vec<_>>()
    };
    assert_eq!(stored(), ["org", "other"]);
    leave(shared, account, 3).await;
    assert!(sync::refresh(shared, account, true).await.is_err());
    listed(&fake, &["org", "other"]);
    next_window(&fake).await;
    sync::refresh(shared, account, false).await.unwrap();
    assert_eq!(count(&fake, "GET /project?workspaceId=org"), 1);
    assert_eq!(count(&fake, "GET /project?workspaceId=other"), 1);
    listed(&fake, &["other", "org"]);
    next_window(&fake).await;
    sync::refresh(shared, account, true).await.unwrap();
    assert_eq!(stored(), ["org", "other"]);
}
