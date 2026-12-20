//! Account contract checks against the real REST mechanism and its loopback fake.
use super::*;
use crate::control::ops::workspace::tests::fixture::Fixture;
use crate::integrations::tracker::{IssueFilter, ReadDepth, TrackerAccounts as _, TrackerRegistry};
use ensemblr_core::{
    Tracker,
    integrations::*,
    review::merge::{IssueCloseOut, LinkedIssue},
};
use ensemblr_kaneo::fake::FakeKaneo;
use ensemblr_protocol::{
    IntegrationsRequest as R, IntegrationsResponse, KaneoAccountState, KaneoCredentialKind,
    SecretValue,
};
use serde_json::json;

/// Returns a fully seeded REST fake with a single organization, project and open issue.
async fn fake() -> FakeKaneo {
    let fake = FakeKaneo::start().await.unwrap();
    fake.sign_in_to(json!({"id":"user","name":"User","email":"user@example.test","image":null,"role":null,"managedProfileFields":[]}));
    fake.seed(ensemblr_kaneo::model::Organization {
        id: "org".into(),
        name: "Organization".into(),
        slug: "org".into(),
        logo: None,
        description: None,
        created_at: "2026-01-01".into(),
        role: None,
    });
    fake.set("/project",json!([{"id":"project","workspaceId":"org","slug":"KAN","name":"Project","createdAt":"2026-01-01","position":0,"lastTaskNumber":1}]));
    fake.set("/column/project",json!([
        {"id":"todo","projectId":"project","name":"To do","slug":"to-do","position":0,"isFinal":false,"createdAt":"x","updatedAt":"x"},
        {"id":"doing","projectId":"project","name":"Doing","slug":"in-progress","position":1,"isFinal":false,"createdAt":"x","updatedAt":"x"},
        {"id":"review","projectId":"project","name":"Review","slug":"in-review","position":2,"isFinal":false,"createdAt":"x","updatedAt":"x"},
        {"id":"later","projectId":"project","name":"Later final","slug":"done","position":4,"isFinal":true,"createdAt":"x","updatedAt":"x"},
        {"id":"first","projectId":"project","name":"First final","slug":"shipped","position":3,"isFinal":true,"createdAt":"x","updatedAt":"x"}
    ]));
    fake.set("/task/issue",json!({"id":"issue","projectId":"project","number":1,"title":"Fix the bug","status":"to-do","priority":"high","description":"Description","createdAt":"2026-01-01"}));
    fake
}
/// Connects `fake` through the public integration request on `shared`, returning the local identity.
async fn connect(shared: &Arc<Shared>, fake: &FakeKaneo) -> KaneoAccountId {
    let response = handle(
        shared,
        R::KaneoConnect {
            address: fake.endpoints.web.clone(),
            api_address: None,
            key: SecretValue::new("fixture-value".into()),
            kind: KaneoCredentialKind::ApiKey,
            expires_at: None,
        },
    )
    .await
    .unwrap();
    match response {
        Response::Integrations(IntegrationsResponse::KaneoSignedIn { account }) => account.id,
        _ => panic!("unexpected response"),
    }
}
/// Verifies connection identity, cache reads, metadata, comments, edits and terminal close-out via the frozen seam.
#[tokio::test]
async fn kaneo_account_contract() {
    let fake = fake().await;
    let fixture = Fixture::with_config(|_| {}).await;
    let shared = &fixture.shared;
    let account = connect(shared, &fake).await;
    assert_eq!(connect(shared, &fake).await, account);
    let implementation = TrackerRegistry::account(account.into());
    assert!(!implementation.capabilities().label_filter);
    let filter = IssueFilter {
        account: Some(account.into()),
        ..IssueFilter::default()
    };
    let listed = implementation
        .issues(shared, &filter, Some(true), true)
        .await
        .unwrap();
    assert_eq!(listed.rows.len(), 1);
    assert_eq!(listed.rows[0].identifier, "KAN-1");
    assert_eq!(listed.rows[0].priority, 2);
    let detail = implementation
        .issue(shared, Some(account.into()), "issue", ReadDepth::Detail)
        .await
        .unwrap();
    assert_eq!(detail.control.state_id, "todo");
    assert_eq!(
        detail.wire.unwrap().description.as_deref(),
        Some("Description")
    );
    let metadata = implementation
        .metadata(shared, account.into(), false)
        .await
        .unwrap();
    assert_eq!(metadata.control.states.len(), 5);
    implementation
        .comment(shared, account.into(), "issue", "Settled")
        .await
        .unwrap();
    assert_eq!(
        implementation
            .comments(shared, account.into(), "issue")
            .await
            .unwrap()[0]
            .body,
        "Settled"
    );
    let linked = LinkedIssue {
        url: listed.rows[0].url.clone(),
        tracker: Tracker::Kaneo(Box::new(KaneoIssueRef {
            organization: KaneoOrganizationId::new("org"),
            issue: KaneoIssueId::new("issue"),
            key: "KAN-1".into(),
            project: KaneoProjectId::new("project"),
        })),
    };
    assert_eq!(
        implementation.close_out(shared, &linked).await,
        IssueCloseOut::Closed
    );
    assert_eq!(fake.column_of("issue").as_deref(), Some("shipped"));
    assert_eq!(
        implementation.close_out(shared, &linked).await,
        IssueCloseOut::AlreadyDone
    );
    assert!(
        fake.requests()
            .iter()
            .any(|r| r == "GET /label/workspace/org")
    );
    assert!(fake.requests().iter().any(|r| r == "GET /label/task/issue"));
}
/// Verifies API priority values against the independent ADR 0249 table.
#[tokio::test]
async fn priorities_follow_the_common_scale() {
    let fake = fake().await;
    let fixture = Fixture::with_config(|_| {}).await;
    let account = connect(&fixture.shared, &fake).await;
    for (name, expected) in [
        ("urgent", 1),
        ("high", 2),
        ("medium", 3),
        ("low", 4),
        ("no-priority", 0),
    ] {
        fake.set("/task/issue",json!({"id":"issue","projectId":"project","number":1,"title":"Issue","status":"to-do","priority":name,"createdAt":"x"}));
        let detail = Implementation
            .issue(
                &fixture.shared,
                Some(account.into()),
                "issue",
                ReadDepth::Detail,
            )
            .await
            .unwrap();
        assert_eq!(detail.wire.unwrap().issue.priority, expected);
    }
}
/// Verifies spec rejection installs no account and later full sync rechecks the contract.
#[tokio::test]
async fn spec_is_checked_on_connect_and_full_sync() {
    let fake = fake().await;
    let fixture = Fixture::with_config(|_| {}).await;
    let account = connect(&fixture.shared, &fake).await;
    let mut received = crate::integrations::linear::tests::follow(&fixture.shared);
    fake.drop_operation("GET", "/task/{id}");
    let failure = sync::refresh(&fixture.shared, account, true)
        .await
        .unwrap_err();
    assert_eq!(
        failure,
        problem::shared_failure(ensemblr_protocol::TrackerProblem::SpecRefused)
    );
    assert!(matches!(
        accounts::get(&fixture.shared, account).unwrap().state,
        KaneoAccountState::SpecRefused { .. }
    ));
    assert!(crate::integrations::linear::tests::notices(&mut received).iter().any(|notice|matches!(notice,ensemblr_protocol::IntegrationsNotice::KaneoSpecRefused {missing,floor} if floor=="v2.29.3" && missing.iter().any(|operation|operation=="GET /task/{id}"))));
    let other = Fixture::with_config(|_| {}).await;
    let response = handle(
        &other.shared,
        R::KaneoConnect {
            address: fake.endpoints.web.clone(),
            api_address: None,
            key: SecretValue::new("fixture-value".into()),
            kind: KaneoCredentialKind::ApiKey,
            expires_at: None,
        },
    )
    .await;
    assert_eq!(
        response.unwrap_err(),
        problem::shared_failure(ensemblr_protocol::TrackerProblem::SpecRefused)
    );
    assert_eq!(accounts::all(&other.shared).len(), 0);
}
/// Verifies 401 marks reconnection, and two instance addresses produce different local accounts.
#[tokio::test]
async fn instances_and_refused_credentials_stay_separate() {
    let first = fake().await;
    let second = fake().await;
    let fixture = Fixture::with_config(|_| {}).await;
    let a = connect(&fixture.shared, &first).await;
    let b = connect(&fixture.shared, &second).await;
    assert_ne!(a, b);
    first.expire_tokens();
    assert!(
        Implementation
            .issue(&fixture.shared, Some(a.into()), "issue", ReadDepth::Detail)
            .await
            .is_err()
    );
    assert_eq!(
        accounts::get(&fixture.shared, a).unwrap().state,
        KaneoAccountState::ReconnectRequired
    );
    assert_eq!(
        accounts::get(&fixture.shared, b).unwrap().state,
        KaneoAccountState::Connected
    );
}
/// Verifies shared asset dispatch uses Kaneo and refuses another origin before network I/O.
#[tokio::test]
async fn assets_use_kaneo_credentials_only_at_the_instance() {
    use std::os::unix::fs::PermissionsExt as _;
    let fake = fake().await;
    let other = FakeKaneo::start().await.unwrap();
    let fixture = Fixture::with_config(|_| {}).await;
    let account = connect(&fixture.shared, &fake).await;
    fake.asset("image", b"image bytes".to_vec());
    let response = super::super::handle(
        &fixture.shared,
        R::IssueAsset {
            account: Some(account.into()),
            url: format!("{}/asset/image", fake.endpoints.api),
        },
    )
    .await
    .unwrap();
    let Response::Integrations(IntegrationsResponse::AssetFile { path }) = response else {
        panic!("missing asset");
    };
    assert_eq!(std::fs::read(&path).unwrap(), b"image bytes");
    assert_eq!(
        std::fs::metadata(path).unwrap().permissions().mode() & 0o777,
        0o600
    );
    let before = other.requests().len();
    let result = super::super::handle(
        &fixture.shared,
        R::IssueAsset {
            account: Some(account.into()),
            url: format!("{}/asset/image", other.endpoints.api),
        },
    )
    .await;
    assert_eq!(
        result.unwrap_err(),
        problem::shared_failure(ensemblr_protocol::TrackerProblem::AssetHostRefused)
    );
    assert_eq!(other.requests().len(), before);
}

/// Verifies paced pauses keep complete rows and resume from completed task work with a virtual clock.
#[tokio::test(start_paused = true)]
async fn paced_sync_resumes_without_losing_cached_rows() {
    let fake = fake().await;
    let fixture = Fixture::with_config(|_| {}).await;
    let shared = &fixture.shared;
    let account = connect(shared, &fake).await;
    sync::refresh(shared, account, true).await.unwrap();
    for number in 2..=130 {
        fake.set(&format!("/task/issue-{number}"),json!({"id":format!("issue-{number}"),"projectId":"project","number":number,"title":"Issue","status":"to-do","priority":"low","createdAt":"x"}));
    }
    let failure = sync::refresh(shared, account, true).await.unwrap_err();
    assert_eq!(
        failure,
        problem::shared_failure(ensemblr_protocol::TrackerProblem::SyncPaused)
    );
    let filter = IssueFilter {
        account: Some(account.into()),
        ..IssueFilter::default()
    };
    assert_eq!(
        Implementation
            .issues(shared, &filter, None, true)
            .await
            .unwrap()
            .rows
            .len(),
        1
    );
    tokio::time::advance(std::time::Duration::from_secs(60)).await;
    fake.advance(std::time::Duration::from_secs(60));
    sync::refresh(shared, account, false).await.unwrap();
    assert_eq!(
        Implementation
            .issues(shared, &filter, None, true)
            .await
            .unwrap()
            .rows
            .len(),
        130
    );
    let labels = fake
        .requests()
        .iter()
        .filter(|r| r.starts_with("GET /label/task/"))
        .count();
    tokio::time::advance(std::time::Duration::from_secs(31)).await;
    sync::refresh(shared, account, false).await.unwrap();
    assert_eq!(
        fake.requests()
            .iter()
            .filter(|r| r.starts_with("GET /label/task/"))
            .count(),
        labels
    );
    assert_eq!(Implementation.freshness(shared)[0].failure, None);
    assert!(Implementation.freshness(shared)[0].fetched_at.is_some());
}
/// Verifies a locally expired session is refused without any HTTP request.
#[tokio::test]
async fn expired_session_never_reaches_the_instance() {
    let fake = fake().await;
    let fixture = Fixture::with_config(|_| {}).await;
    let account = connect(&fixture.shared, &fake).await;
    let row = accounts::get(&fixture.shared, account).unwrap();
    accounts::save(
        &fixture.shared,
        &ensemblr_protocol::KaneoAccountInfo {
            expires_at: Some(0),
            ..row
        },
        KaneoCredentialKind::Session,
    )
    .unwrap();
    let before = fake.requests().len();
    assert!(
        Implementation
            .issue(
                &fixture.shared,
                Some(account.into()),
                "issue",
                ReadDepth::Detail
            )
            .await
            .is_err()
    );
    assert_eq!(fake.requests().len(), before);
    assert_eq!(
        accounts::get(&fixture.shared, account).unwrap().state,
        KaneoAccountState::ReconnectRequired
    );
}
/// Verifies an unreachable instance installs no identity and leaves other tracker accounts usable.
#[tokio::test]
async fn unreachable_connect_installs_nothing() {
    let fake = fake().await;
    fake.fail(ensemblr_kaneo::fake::Failure::Unreachable);
    let fixture = Fixture::with_config(|_| {}).await;
    let result = handle(
        &fixture.shared,
        R::KaneoConnect {
            address: fake.endpoints.web.clone(),
            api_address: None,
            key: SecretValue::new("fixture-value".into()),
            kind: KaneoCredentialKind::ApiKey,
            expires_at: None,
        },
    )
    .await;
    assert!(result.is_err());
    assert_eq!(accounts::all(&fixture.shared).len(), 0);
}
/// Exercises the phase-29 neutral read contract for `implementation` on `shared` and `account`.
async fn shared_read_contract(
    implementation: &dyn crate::integrations::tracker::TrackerAccounts,
    shared: &Arc<Shared>,
    account: TrackerAccountRef,
    issue: &str,
    state: &str,
) {
    assert!(
        implementation
            .accounts(shared)
            .iter()
            .any(|a| a.account == account)
    );
    implementation
        .refresh(shared, ensemblr_protocol::IssueScope::Unstarted, true)
        .await;
    let filter = IssueFilter {
        account: Some(account),
        control: true,
        ..IssueFilter::default()
    };
    let list = implementation
        .issues(shared, &filter, None, true)
        .await
        .unwrap();
    assert_ne!(list.control_rows.len(), 0);
    let detail = implementation
        .issue(shared, Some(account), issue, ReadDepth::Detail)
        .await
        .unwrap();
    assert_eq!(detail.control.state_id, state);
    assert!(detail.wire.is_some());
    assert!(
        implementation
            .metadata(shared, account, false)
            .await
            .unwrap()
            .wire
            .is_some()
    );
    implementation
        .comment(shared, account, issue, "Settled at the common seam")
        .await
        .unwrap();
    assert_ne!(
        implementation
            .comments(shared, account, issue)
            .await
            .unwrap()
            .len(),
        0
    );
    shared_write_contract(implementation, shared, account).await;
    shared_close_contract(implementation, shared, account, issue).await;
}
/// Runs the same phase-29 read contract over `FakeLinear` and `FakeKaneo` in one daemon.
#[tokio::test(flavor = "multi_thread")]
async fn both_implementations_obey_the_shared_read_contract() {
    let (linear, fixture) = crate::integrations::linear::tests::world().await;
    let linear_account =
        crate::integrations::linear::tests::sign_in(&fixture.shared, &linear, "org-a").await;
    let kaneo = fake().await;
    let kaneo_account = connect(&fixture.shared, &kaneo).await;
    for (account, issue, state) in [
        (
            TrackerAccountRef::Linear(linear_account),
            "ENG-1",
            "team-a-todo",
        ),
        (TrackerAccountRef::Kaneo(kaneo_account), "issue", "todo"),
    ] {
        shared_read_contract(
            TrackerRegistry::account(account),
            &fixture.shared,
            account,
            issue,
            state,
        )
        .await;
    }
    let merged = TrackerRegistry
        .issues(&fixture.shared, &IssueFilter::default(), None, true)
        .await
        .unwrap();
    assert!(
        merged
            .rows
            .iter()
            .any(|r| matches!(r.account, Some(TrackerAccountRef::Kaneo(_))))
    );
    assert!(
        merged
            .rows
            .iter()
            .any(|r| matches!(r.account, Some(TrackerAccountRef::Linear(_))))
    );
}

/// Verifies one short 429 is retried once, with paused Tokio time and the fake's one-shot backoff.
#[tokio::test(start_paused = true)]
async fn short_rate_limit_is_retried_once() {
    let fake = fake().await;
    let fixture = Fixture::with_config(|_| {}).await;
    let account = connect(&fixture.shared, &fake).await;
    fake.fail(ensemblr_kaneo::fake::Failure::RateLimitedOnce);
    let task: ensemblr_kaneo::model::Task =
        call::request(&fixture.shared, account, "GET", "/task/issue", None)
            .await
            .unwrap();
    assert_eq!(task.id, "issue");
    assert_eq!(
        fake.requests()
            .iter()
            .filter(|r| *r == "GET /task/issue")
            .count(),
        2
    );
    fake.fail(ensemblr_kaneo::fake::Failure::RateLimited);
    assert!(
        call::request::<serde_json::Value>(&fixture.shared, account, "GET", "/task/issue", None)
            .await
            .is_err()
    );
    assert_eq!(
        fake.requests()
            .iter()
            .filter(|r| *r == "GET /task/issue")
            .count(),
        3
    );
}

/// Verifies directives use cached column targets and absent-account close-out emits its own notice.
#[tokio::test]
async fn directives_use_column_targets_and_missing_accounts_skip_close_out() {
    let fake = fake().await;
    let fixture = Fixture::with_config(|_| {}).await;
    let shared = &fixture.shared;
    let account = connect(shared, &fake).await;
    sync::refresh(shared, account, true).await.unwrap();
    let origin = fixture.root(ensemblr_core::modes::SessionModes::OFF);
    let tracker = Tracker::Kaneo(Box::new(KaneoIssueRef {
        organization: KaneoOrganizationId::new("org"),
        issue: KaneoIssueId::new("issue"),
        key: "KAN-1".into(),
        project: KaneoProjectId::new("project"),
    }));
    shared
        .state
        .records()
        .workspaces
        .get_mut(&fixture.workspace)
        .unwrap()
        .workspace
        .source = ensemblr_core::workspace::Source::Issue {
        title: "Issue".into(),
        url: "http://example.test/issue".into(),
        tracker: tracker.clone(),
    };
    let facts = crate::integrations::linear::tests::facts(ensemblr_policy::Role::Root, false);
    let text = Implementation
        .directive(shared, origin.session().unwrap(), &facts, None)
        .unwrap();
    assert!(text.contains("in-progress"));
    assert!(text.contains("in-review"));
    assert!(text.contains("kaneo_get_issue"));
    drop(fake);
    assert_eq!(
        Implementation
            .directive(shared, origin.session().unwrap(), &facts, None)
            .as_deref(),
        Some(text.as_str())
    );
    let mut received = crate::integrations::linear::tests::follow(shared);
    accounts::delete(shared, account).unwrap();
    let linked = LinkedIssue {
        url: "http://example.test/issue".into(),
        tracker,
    };
    assert_eq!(
        Implementation.close_out(shared, &linked).await,
        IssueCloseOut::Failed
    );
    assert!(
        crate::integrations::linear::tests::notices(&mut received)
            .iter()
            .any(|notice| matches!(
                notice,
                ensemblr_protocol::IntegrationsNotice::KaneoCloseOutSkipped { .. }
            ))
    );
}

/// Verifies seam writes update the cached list immediately, including opaque ids ending in digits.
#[tokio::test]
async fn writes_update_the_cached_rows() {
    use crate::control::ops::workspace::linear::{Change, NewIssue};
    let fake = fake().await;
    let fixture = Fixture::with_config(|_| {}).await;
    let shared = &fixture.shared;
    let account = connect(shared, &fake).await;
    sync::refresh(shared, account, true).await.unwrap();
    let new = NewIssue {
        team_id: "project".into(),
        title: "New work".into(),
        description: None,
        state_id: Some("todo".into()),
        assignee_id: None,
        priority: Some(2),
        label_ids: Vec::new(),
        project_id: None,
    };
    let created = Implementation
        .create(shared, account.into(), &new)
        .await
        .unwrap();
    let change = Change {
        state_id: Some("doing".into()),
        assignee_id: None,
        priority: Some(3),
        title: Some("Renamed work".into()),
        description: None,
    };
    Implementation
        .update(shared, account.into(), &created.id, &change)
        .await
        .unwrap();
    let rows = Implementation
        .issues(
            shared,
            &IssueFilter {
                account: Some(account.into()),
                ..IssueFilter::default()
            },
            None,
            true,
        )
        .await
        .unwrap()
        .rows;
    let updated = rows.iter().find(|r| r.title == "Renamed work").unwrap();
    assert_eq!(updated.priority, 3);
    assert_eq!(updated.state, IssueState::Started);
}

/// Verifies the five-minute full-sync boundary overrides a recent delta with paused Tokio time.
#[tokio::test(start_paused = true)]
async fn full_sync_staleness_is_five_minutes() {
    let fake = fake().await;
    let fixture = Fixture::with_config(|_| {}).await;
    let account = connect(&fixture.shared, &fake).await;
    sync::refresh(&fixture.shared, account, true).await.unwrap();
    let count = || {
        fake.requests()
            .iter()
            .filter(|r| *r == "GET /openapi")
            .count()
    };
    let before = count();
    tokio::time::advance(std::time::Duration::from_secs(299)).await;
    fake.advance(std::time::Duration::from_secs(299));
    sync::refresh(&fixture.shared, account, false)
        .await
        .unwrap();
    assert_eq!(count(), before);
    tokio::time::advance(std::time::Duration::from_secs(2)).await;
    sync::refresh(&fixture.shared, account, false)
        .await
        .unwrap();
    assert_eq!(count(), before + 1);
}

/// Verifies a failed Kaneo account narrows a merged read without hiding Linear, and recovery clears the omission.
#[tokio::test(flavor = "multi_thread")]
async fn merged_failures_narrow_once_and_recover() {
    let (linear, fixture) = crate::integrations::linear::tests::world().await;
    crate::integrations::linear::tests::sign_in(&fixture.shared, &linear, "org-a").await;
    let fake = fake().await;
    let account = connect(&fixture.shared, &fake).await;
    sync::refresh(&fixture.shared, account, true).await.unwrap();
    let mut received = crate::integrations::linear::tests::follow(&fixture.shared);
    fake.fail(ensemblr_kaneo::fake::Failure::Unreachable);
    let failed = TrackerRegistry
        .issues(&fixture.shared, &IssueFilter::default(), Some(true), false)
        .await
        .unwrap();
    assert!(
        failed
            .rows
            .iter()
            .all(|row| matches!(row.account, Some(TrackerAccountRef::Linear(_))))
    );
    assert_eq!(failed.notices.len(), 1);
    let notices = crate::integrations::linear::tests::notices(&mut received);
    assert_eq!(
        notices
            .iter()
            .filter(|n| matches!(
                n,
                ensemblr_protocol::IntegrationsNotice::KaneoNarrowed { .. }
            ))
            .count(),
        1
    );
    TrackerRegistry
        .issues(&fixture.shared, &IssueFilter::default(), Some(true), false)
        .await
        .unwrap();
    let notices = crate::integrations::linear::tests::notices(&mut received);
    assert_eq!(
        notices
            .iter()
            .filter(|n| matches!(
                n,
                ensemblr_protocol::IntegrationsNotice::KaneoNarrowed { .. }
            ))
            .count(),
        0
    );
    fake.heal();
    let recovered = TrackerRegistry
        .issues(&fixture.shared, &IssueFilter::default(), Some(false), true)
        .await
        .unwrap();
    assert_eq!(recovered.notices.len(), 0);
    assert!(
        recovered
            .rows
            .iter()
            .any(|r| r.account == Some(account.into()))
    );
}

/// Checks create and update on `implementation` through `account` in `shared`, using advertised workflow ids.
async fn shared_write_contract(
    implementation: &dyn crate::integrations::tracker::TrackerAccounts,
    shared: &Arc<Shared>,
    account: TrackerAccountRef,
) {
    let tables = implementation
        .metadata(shared, account, false)
        .await
        .unwrap()
        .control;
    let initial = tables
        .states
        .iter()
        .find(|s| matches!(s.kind.as_deref(), Some("backlog" | "unstarted")))
        .unwrap();
    let started = tables
        .states
        .iter()
        .find(|s| s.kind.as_deref() == Some("started"))
        .unwrap();
    let new = crate::control::ops::workspace::linear::NewIssue {
        team_id: initial.team_id.clone(),
        title: "Common seam work".into(),
        description: None,
        state_id: Some(initial.id.clone()),
        assignee_id: None,
        priority: Some(2),
        label_ids: Vec::new(),
        project_id: None,
    };
    let created = implementation.create(shared, account, &new).await.unwrap();
    let change = crate::control::ops::workspace::linear::Change {
        state_id: Some(started.id.clone()),
        assignee_id: None,
        priority: Some(3),
        title: Some("Updated at the seam".into()),
        description: None,
    };
    let updated = implementation
        .update(shared, account, &created.id, &change)
        .await
        .unwrap();
    assert_eq!(updated.priority, 3);
    assert_eq!(updated.state_id, started.id);
}
/// Checks identity resolution and idempotent close-out of `issue` through `implementation`, `shared` and `account`.
async fn shared_close_contract(
    implementation: &dyn crate::integrations::tracker::TrackerAccounts,
    shared: &Arc<Shared>,
    account: TrackerAccountRef,
    issue: &str,
) {
    let detail = implementation
        .issue(shared, Some(account), issue, ReadDepth::Detail)
        .await
        .unwrap();
    let row = detail.wire.unwrap().issue;
    let container = row.container.unwrap();
    let tracker = match row.key {
        TrackerKey::Linear {
            organization,
            issue,
        } => Tracker::Linear(Box::new(LinearIssueRef {
            organization,
            issue,
            identifier: row.identifier,
            team: LinearTeamId::new(container.id),
        })),
        TrackerKey::Kaneo { organization, key } => Tracker::Kaneo(Box::new(KaneoIssueRef {
            organization,
            key,
            issue: KaneoIssueId::new(detail.control.id),
            project: KaneoProjectId::new(container.id),
        })),
        _ => panic!("unexpected tracker"),
    };
    assert_eq!(implementation.account_for(shared, &tracker), Some(account));
    let linked = LinkedIssue {
        url: row.url,
        tracker,
    };
    assert_eq!(
        implementation.close_out(shared, &linked).await,
        IssueCloseOut::Closed
    );
    assert_eq!(
        implementation.close_out(shared, &linked).await,
        IssueCloseOut::AlreadyDone
    );
    assert_eq!(implementation.check(shared).len(), 0);
}
