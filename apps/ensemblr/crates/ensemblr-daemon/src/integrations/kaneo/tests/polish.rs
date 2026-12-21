//! Pacing by the instance's own window, what each sync reads, what it pushes
//! and what an account is called (ADR 0257).
use super::*;
use crate::integrations::linear::tests::{follow, notices};
use ensemblr_protocol::{
    IntegrationsNotice, IntegrationsUpdate, IssueScope, ServerFrame, TrackerProblem, Update,
};
use std::time::Duration;
use tokio::sync::mpsc;

/// Returns a fake whose organization holds `count` projects, `p0` onwards.
async fn fake_with_projects(count: u32) -> FakeKaneo {
    let fake = fake().await;
    seed_projects(&fake, 0..count);
    fake
}

/// Makes `fake` list the projects numbered `numbers`, and no others.
fn seed_projects(fake: &FakeKaneo, numbers: std::ops::Range<u32>) {
    let projects: Vec<_> = numbers
        .map(|n| json!({"id":format!("p{n}"),"workspaceId":"org","slug":format!("P{n}"),"name":format!("Project {n}"),"createdAt":"x","position":n,"lastTaskNumber":1}))
        .collect();
    fake.set("/project", json!(projects));
}

/// Moves both the daemon's clock and `fake`'s on by `seconds`.
async fn pass(fake: &FakeKaneo, seconds: u64) {
    tokio::time::advance(Duration::from_secs(seconds)).await;
    fake.advance(Duration::from_secs(seconds));
}

/// Returns the requests `fake` got after its first `before`.
fn since(fake: &FakeKaneo, before: usize) -> Vec<String> {
    fake.requests().split_off(before)
}

/// Returns how many full syncs `fake` has seen start.
fn full_syncs(fake: &FakeKaneo) -> usize {
    fake.requests()
        .iter()
        .filter(|r| *r == "GET /openapi")
        .count()
}

/// Reads the seeded issue through `account`'s lane in `shared`, as a user's
/// read does; returns its failure.
async fn read_issue(shared: &Arc<Shared>, account: KaneoAccountId) -> Result<(), Failure> {
    call::request::<serde_json::Value>(shared, account, "GET", "/task/issue", None)
        .await
        .map(|_| ())
}

/// Lets the feed flush, then returns how many times `received` was told the
/// accounts changed, and how many times a Kaneo sync was said to be paused.
async fn pushes(received: &mut mpsc::Receiver<ServerFrame>) -> (usize, usize) {
    tokio::time::sleep(Duration::from_millis(200)).await;
    let (mut changed, mut paused) = (0, 0);
    while let Ok(frame) = received.try_recv() {
        let ServerFrame::Update {
            update: Update::Integrations(update),
            ..
        } = frame
        else {
            continue;
        };
        match update {
            IntegrationsUpdate::Changed { .. } => changed += 1,
            IntegrationsUpdate::Notice {
                notice: IntegrationsNotice::KaneoSyncPaused,
                ..
            } => paused += 1,
            _ => {}
        }
    }
    (changed, paused)
}

#[tokio::test(start_paused = true)]
async fn polling_sixteen_projects_every_minute_never_pauses() {
    let fake = fake_with_projects(16).await;
    let fixture = Fixture::with_config(|_| {}).await;
    let account = connect(&fixture.shared, &fake).await;
    sync::refresh(&fixture.shared, account, false)
        .await
        .unwrap();
    for minute in 1..=11 {
        pass(&fake, 59).await;
        sync::refresh(&fixture.shared, account, false)
            .await
            .unwrap_or_else(|failure| panic!("minute {minute}: {failure:?}"));
    }
}

#[tokio::test(start_paused = true)]
async fn a_spent_window_opens_again_at_its_reset() {
    let fake = fake().await;
    let fixture = Fixture::with_config(|_| {}).await;
    let account = connect(&fixture.shared, &fake).await;
    pass(&fake, 30).await;
    fake.spend(97);
    read_issue(&fixture.shared, account).await.unwrap();
    assert_eq!(
        read_issue(&fixture.shared, account).await.unwrap_err(),
        problem::shared_failure(TrackerProblem::SyncPaused)
    );
    pass(&fake, 31).await;
    read_issue(&fixture.shared, account).await.unwrap();
    read_issue(&fixture.shared, account).await.unwrap();
}

#[tokio::test(start_paused = true)]
async fn a_session_token_has_no_local_cap() {
    let fake = fake().await;
    let fixture = Fixture::with_config(|_| {}).await;
    let account = connect_session(&fixture.shared, &fake).await;
    for _ in 0..120 {
        read_issue(&fixture.shared, account).await.unwrap();
    }
}

#[tokio::test(start_paused = true)]
async fn a_sync_leaves_a_fifth_of_a_small_limit_for_the_user() {
    let fake = fake_with_projects(16).await;
    fake.rate_limit(10);
    let fixture = Fixture::with_config(|_| {}).await;
    let account = connect(&fixture.shared, &fake).await;
    let paused = problem::shared_failure(TrackerProblem::SyncPaused);
    assert_eq!(
        sync::refresh(&fixture.shared, account, true)
            .await
            .unwrap_err(),
        paused
    );
    read_issue(&fixture.shared, account).await.unwrap();
    read_issue(&fixture.shared, account).await.unwrap();
    assert_eq!(
        read_issue(&fixture.shared, account).await.unwrap_err(),
        paused
    );
}

#[tokio::test(start_paused = true)]
async fn a_delta_reads_project_lists_and_boards_only() {
    let fake = fake_with_projects(16).await;
    let fixture = Fixture::with_config(|_| {}).await;
    let shared = &fixture.shared;
    let account = connect(shared, &fake).await;
    fake.set(
        "/column/p0",
        json!([{"id":"old","projectId":"p0","name":"Old","slug":"old","position":0,"isFinal":false,"createdAt":"x","updatedAt":"x"}]),
    );
    sync::refresh(shared, account, true).await.unwrap();
    let seeded = cache::tables(shared, account).unwrap().columns;
    assert!(seeded.iter().any(|c| c.project_id == "p0"));
    pass(&fake, 61).await;
    let before = fake.requests().len();
    sync::refresh(shared, account, false).await.unwrap();
    let delta = since(&fake, before);
    assert_eq!(delta.len(), 17, "{delta:#?}");
    assert_eq!(delta[0], "GET /project?workspaceId=org");
    assert!(delta[1..].iter().all(|r| r.starts_with("GET /task/tasks/")));
    seed_projects(&fake, 1..17);
    pass(&fake, 61).await;
    let before = fake.requests().len();
    sync::refresh(shared, account, false).await.unwrap();
    let delta = since(&fake, before);
    assert_eq!(delta.len(), 18, "{delta:#?}");
    assert!(delta.iter().any(|r| r == "GET /column/p16"));
    let tables = cache::tables(shared, account).unwrap();
    assert_eq!(tables.projects.len(), 16);
    assert!(!tables.projects.iter().any(|p| p.id == "p0"));
    assert!(!tables.columns.iter().any(|c| c.project_id == "p0"));
}

#[tokio::test(start_paused = true)]
async fn a_paused_sync_pushes_no_account_info() {
    let fake = fake().await;
    let fixture = Fixture::with_config(|_| {}).await;
    let shared = &fixture.shared;
    let account = connect(shared, &fake).await;
    sync::refresh(shared, account, true).await.unwrap();
    let mut received = follow(shared);
    pushes(&mut received).await;
    pass(&fake, 31).await;
    fake.spend(100);
    assert!(sync::refresh(shared, account, false).await.is_err());
    assert!(sync::refresh(shared, account, false).await.is_err());
    assert_eq!(pushes(&mut received).await, (0, 0));
}

#[tokio::test(start_paused = true)]
async fn a_refused_credential_is_announced_once() {
    let fake = fake().await;
    let fixture = Fixture::with_config(|_| {}).await;
    let shared = &fixture.shared;
    let account = connect(shared, &fake).await;
    sync::refresh(shared, account, true).await.unwrap();
    let mut received = follow(shared);
    pushes(&mut received).await;
    fake.expire_tokens();
    pass(&fake, 31).await;
    assert!(sync::refresh(shared, account, false).await.is_err());
    assert_eq!(pushes(&mut received).await.0, 1);
    assert!(sync::refresh(shared, account, false).await.is_err());
    assert_eq!(pushes(&mut received).await.0, 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn one_refresh_click_runs_one_full_sync() {
    let fake = fake_with_projects(16).await;
    let fixture = Fixture::with_config(|_| {}).await;
    let shared = &fixture.shared;
    let account = connect(shared, &fake).await;
    let connected = full_syncs(&fake);
    for click in 1..=2 {
        let (list, metadata) = tokio::join!(
            crate::integrations::handle(
                shared,
                R::Issues {
                    account: None,
                    filter: ensemblr_protocol::TrackerFilter::default(),
                    force: true,
                    quiet: true,
                },
            ),
            crate::integrations::handle(
                shared,
                R::IssueMetadata {
                    account: Some(account.into()),
                    force: true,
                },
            ),
        );
        list.unwrap();
        metadata.unwrap();
        assert_eq!(full_syncs(&fake) - connected, click);
    }
}

#[tokio::test(start_paused = true)]
async fn a_forced_read_asked_before_a_full_sync_ended_is_answered_by_it() {
    let fake = fake().await;
    let fixture = Fixture::with_config(|_| {}).await;
    let shared = &fixture.shared;
    let account = connect(shared, &fake).await;
    let asked = sync::mark(shared);
    sync::refresh(shared, account, true).await.unwrap();
    let before = fake.requests().len();
    sync::refresh_since(shared, account, true, asked)
        .await
        .unwrap();
    assert_eq!(since(&fake, before), Vec::<String>::new());
    sync::refresh(shared, account, true).await.unwrap();
    assert!(since(&fake, before).contains(&"GET /openapi".to_owned()));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_paced_read_narrows_the_list_without_a_pushed_notice() {
    let fake = fake().await;
    let fixture = Fixture::with_config(|_| {}).await;
    let shared = &fixture.shared;
    let account = connect(shared, &fake).await;
    sync::refresh(shared, account, true).await.unwrap();
    let mut received = follow(shared);
    call::lane(shared, account)
        .lock()
        .await
        .observe(tokio::time::Instant::now(), left(0), None);
    let paused = TrackerRegistry
        .issues(shared, &IssueFilter::default(), Some(true), false)
        .await
        .unwrap();
    assert_eq!(paused.notices.len(), 1);
    assert_eq!(paused.notices[0].problem, TrackerProblem::SyncPaused);
    assert_eq!(paused.rows.len(), 1);
    let narrowed = notices(&mut received)
        .into_iter()
        .filter(|n| matches!(n, IntegrationsNotice::KaneoNarrowed { .. }))
        .count();
    assert_eq!(narrowed, 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn two_accounts_asked_together_each_run_one_full_sync() {
    let (first, second) = (fake().await, fake().await);
    let fixture = Fixture::with_config(|_| {}).await;
    let shared = &fixture.shared;
    connect(shared, &first).await;
    connect(shared, &second).await;
    let connected = (full_syncs(&first), full_syncs(&second));
    let (one, two) = tokio::join!(
        Implementation.refresh(shared, IssueScope::Window, true),
        Implementation.refresh(shared, IssueScope::Window, true),
    );
    drop((one, two));
    assert_eq!(full_syncs(&first) - connected.0, 1);
    assert_eq!(full_syncs(&second) - connected.1, 1);
}

#[tokio::test(start_paused = true)]
async fn a_request_that_arrives_half_way_joins_only_the_syncs_still_to_end() {
    let (first, second) = (fake().await, fake().await);
    let fixture = Fixture::with_config(|_| {}).await;
    let shared = &fixture.shared;
    let done = connect(shared, &first).await;
    let pending = connect(shared, &second).await;
    let connected = (full_syncs(&first), full_syncs(&second));
    let earlier = sync::mark(shared);
    sync::refresh_since(shared, done, true, earlier)
        .await
        .unwrap();
    let later = sync::mark(shared);
    for (account, asked) in [(pending, earlier), (done, later), (pending, later)] {
        sync::refresh_since(shared, account, true, asked)
            .await
            .unwrap();
    }
    assert_eq!(full_syncs(&first) - connected.0, 2);
    assert_eq!(full_syncs(&second) - connected.1, 1);
}

#[tokio::test(start_paused = true)]
async fn an_account_is_named_by_its_instance() {
    let fake = fake().await;
    fake.set("/config", json!({"instanceName":"  North\u{7}star "}));
    let fixture = Fixture::with_config(|_| {}).await;
    let shared = &fixture.shared;
    let account = connect(shared, &fake).await;
    let name = || accounts::get(shared, account).unwrap().instance_name;
    assert_eq!(name().as_deref(), Some("Northstar"));
    assert_eq!(Implementation.accounts(shared)[0].owner.name, "Northstar");
    fake.set("/config", json!({"instanceName":"R".repeat(500)}));
    sync::refresh(shared, account, true).await.unwrap();
    assert_eq!(name(), Some("R".repeat(80)));
    fake.set("/config", json!({}));
    sync::refresh(shared, account, true).await.unwrap();
    assert_eq!(name(), Some("R".repeat(80)));
    fake.fail(ensemblr_kaneo::fake::Failure::Unreachable);
    let failed = Implementation
        .issues(shared, &IssueFilter::default(), Some(true), true)
        .await
        .unwrap();
    assert_eq!(failed.notices[0].organization_name, "R".repeat(80));
}

#[tokio::test(start_paused = true)]
async fn an_unnamed_instance_is_called_by_its_host() {
    let fake = fake().await;
    let fixture = Fixture::with_config(|_| {}).await;
    let shared = &fixture.shared;
    let account = connect(shared, &fake).await;
    sync::refresh(shared, account, true).await.unwrap();
    assert_eq!(accounts::get(shared, account).unwrap().instance_name, None);
    let host = fake.endpoints.web.split_once("://").unwrap().1;
    assert_eq!(Implementation.accounts(shared)[0].owner.name, host);
}
