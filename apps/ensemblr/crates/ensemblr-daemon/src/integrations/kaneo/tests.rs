//! Account contract checks against the real REST mechanism and its loopback fake.
mod consumers;
mod delivery;
mod polish;
mod reconnect;
mod regressions;
mod sign_in;
mod sign_out;
use super::*;
use crate::control::ops::workspace::tests::fixture::Fixture;
use crate::control::ops::workspace::trackers::{Backend, Trouble};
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
pub(crate) async fn fake() -> FakeKaneo {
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
/// Asks `shared` to connect `fake` with a credential of `kind`, a browser
/// session's expiring in an hour; returns the request's answer.
async fn ask_to_connect(
    shared: &Arc<Shared>,
    fake: &FakeKaneo,
    kind: KaneoCredentialKind,
) -> Result<Response, Failure> {
    let (key, expires_at) = match kind {
        KaneoCredentialKind::Session => (
            "fake-session",
            Some(chrono::Utc::now().timestamp_millis() + 3_600_000),
        ),
        KaneoCredentialKind::ApiKey => ("fixture-value", None),
    };
    handle(
        shared,
        R::KaneoConnect {
            address: fake.endpoints.web.clone(),
            api_address: None,
            key: SecretValue::new(key.into()),
            kind,
            expires_at,
        },
    )
    .await
}
/// Connects `fake` on `shared` as [`ask_to_connect`] does, returning the local
/// identity.
async fn connect_as(
    shared: &Arc<Shared>,
    fake: &FakeKaneo,
    kind: KaneoCredentialKind,
) -> KaneoAccountId {
    match ask_to_connect(shared, fake, kind).await.unwrap() {
        Response::Integrations(IntegrationsResponse::KaneoSignedIn { account }) => account.id,
        _ => panic!("unexpected response"),
    }
}
/// Connects `fake` through the public integration request on `shared`, returning the local identity.
pub(crate) async fn connect(shared: &Arc<Shared>, fake: &FakeKaneo) -> KaneoAccountId {
    connect_as(shared, fake, KaneoCredentialKind::ApiKey).await
}
/// Connects `fake` on `shared` with a browser session token that expires in an
/// hour, returning the local identity.
async fn connect_session(shared: &Arc<Shared>, fake: &FakeKaneo) -> KaneoAccountId {
    connect_as(shared, fake, KaneoCredentialKind::Session).await
}
/// Returns how many of `fake`'s requests are `request`.
fn count(fake: &FakeKaneo, request: &str) -> usize {
    fake.requests().iter().filter(|r| *r == request).count()
}
/// Moves both the daemon's clock and `fake`'s on by `seconds`.
async fn pass(fake: &FakeKaneo, seconds: u64) {
    tokio::time::advance(std::time::Duration::from_secs(seconds)).await;
    fake.advance(std::time::Duration::from_secs(seconds));
}
/// Reads the seeded issue through `account`'s lane in `shared`, as a user's
/// read does; returns its failure.
async fn read_issue(shared: &Arc<Shared>, account: KaneoAccountId) -> Result<(), Failure> {
    call::request::<serde_json::Value>(shared, account, "GET", "/task/issue", None)
        .await
        .map(|_| ())
}
/// Writes `text` as the `.ensemblr/settings.toml` of the checkout of
/// `fixture`'s Project.
fn write_settings(fixture: &Fixture, text: &str) {
    let shared = &fixture.shared;
    let project = shared.state.records().workspaces[&fixture.workspace]
        .workspace
        .project;
    let root = shared.state.records().projects[&project].place.path.clone();
    std::fs::create_dir_all(root.join(".ensemblr")).unwrap();
    std::fs::write(root.join(".ensemblr/settings.toml"), text).unwrap();
}
/// Adds the organization `id`, named `name`, to `fake`'s.
fn seed_organization(fake: &FakeKaneo, id: &str, name: &str) {
    fake.seed(ensemblr_kaneo::model::Organization {
        id: id.into(),
        name: name.into(),
        slug: id.into(),
        logo: None,
        description: None,
        created_at: "x".into(),
        role: None,
    });
}
/// Returns what an instance that names no limit and no reset says when it has
/// `remaining` calls left.
fn left(remaining: u32) -> ensemblr_kaneo::pacing::Quota {
    ensemblr_kaneo::pacing::Quota {
        remaining: Some(remaining),
        ..ensemblr_kaneo::pacing::Quota::default()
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
        Ok(IssueCloseOut::Closed)
    );
    assert_eq!(fake.column_of("issue").as_deref(), Some("shipped"));
    assert_eq!(
        implementation.close_out(shared, &linked).await,
        Ok(IssueCloseOut::AlreadyDone)
    );
    assert!(
        fake.requests()
            .iter()
            .any(|r| r == "GET /label/workspace/org")
    );
    assert!(fake.requests().iter().any(|r| r == "GET /label/task/issue"));
}
/// Verifies API priority values against the independent ADR 0254 table.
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
/// Verifies an account whose server failed the spec check fails a close-out,
/// with no notice that it is missing.
#[tokio::test]
async fn a_close_out_on_a_server_that_failed_the_spec_check_fails_and_reports_no_missing_account() {
    let fake = fake().await;
    let fixture = Fixture::with_config(|_| {}).await;
    let shared = &fixture.shared;
    let account = connect(shared, &fake).await;
    fake.drop_operation("GET", "/task/{id}");
    assert!(sync::refresh(shared, account, true).await.is_err());
    let mut received = crate::integrations::linear::tests::follow(shared);
    let linked = LinkedIssue {
        url: "http://example.test/issue".into(),
        tracker: Tracker::Kaneo(Box::new(KaneoIssueRef {
            organization: KaneoOrganizationId::new("org"),
            issue: KaneoIssueId::new("issue"),
            key: "KAN-1".into(),
            project: KaneoProjectId::new("project"),
        })),
    };

    assert_eq!(
        Implementation.close_out(shared, &linked).await,
        Ok(IssueCloseOut::Failed)
    );
    assert!(
        !crate::integrations::linear::tests::notices(&mut received)
            .iter()
            .any(|notice| matches!(
                notice,
                ensemblr_protocol::IntegrationsNotice::KaneoCloseOutSkipped { .. }
            ))
    );
}

/// Verifies accounts that can't be read fail a close-out, with no notice
/// that one is missing.
#[tokio::test]
async fn a_close_out_that_cant_read_the_accounts_fails_and_reports_no_missing_account() {
    let fake = fake().await;
    let fixture = Fixture::with_config(|_| {}).await;
    let shared = &fixture.shared;
    connect(shared, &fake).await;
    shared
        .state
        .store()
        .local(|sql| Ok(sql.execute_batch("UPDATE kaneo_accounts SET info = 'broken'")?))
        .unwrap();
    let mut received = crate::integrations::linear::tests::follow(shared);
    let linked = LinkedIssue {
        url: "http://example.test/issue".into(),
        tracker: Tracker::Kaneo(Box::new(KaneoIssueRef {
            organization: KaneoOrganizationId::new("org"),
            issue: KaneoIssueId::new("issue"),
            key: "KAN-1".into(),
            project: KaneoProjectId::new("project"),
        })),
    };

    assert_eq!(
        Implementation.close_out(shared, &linked).await,
        Ok(IssueCloseOut::Failed)
    );
    assert!(
        !crate::integrations::linear::tests::notices(&mut received)
            .iter()
            .any(|notice| matches!(
                notice,
                ensemblr_protocol::IntegrationsNotice::KaneoCloseOutSkipped { .. }
            ))
    );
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
    let response = ask_to_connect(&other.shared, &fake, KaneoCredentialKind::ApiKey).await;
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
    fake.without_rate_headers();
    let fixture = Fixture::with_config(|_| {}).await;
    let shared = &fixture.shared;
    let account = connect(shared, &fake).await;
    sync::refresh(shared, account, true).await.unwrap();
    for number in 2..=130 {
        fake.set(&format!("/task/issue-{number}"),json!({"id":format!("issue-{number}"),"projectId":"project","number":number,"title":"Issue","status":"to-do","priority":"low","createdAt":"x"}));
    }
    call::lane(shared, account)
        .lock()
        .await
        .observe(tokio::time::Instant::now(), left(5), None);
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
    let control = Backend(Arc::new(Implementation), true, None);
    let local = control.accounts(shared);
    let listed = control
        .issues(shared, &local[0], None, None, false)
        .await
        .unwrap();
    assert_eq!(listed.len(), 1, "a paced account keeps its cached rows");
    pass(&fake, 60).await;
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
/// Verifies a paced account answers one organization's control list from its
/// cached rows and refuses another that has none.
#[tokio::test(start_paused = true)]
async fn paced_control_list_refuses_an_organization_without_cached_rows() {
    let fake = fake().await;
    fake.without_rate_headers();
    fake.seed(ensemblr_kaneo::model::Organization {
        id: "other".into(),
        name: "Other".into(),
        slug: "other".into(),
        logo: None,
        description: None,
        created_at: "2026-01-01".into(),
        role: None,
    });
    let fixture = Fixture::with_config(|_| {}).await;
    let shared = &fixture.shared;
    let account = connect(shared, &fake).await;
    sync::refresh(shared, account, true).await.unwrap();
    call::lane(shared, account)
        .lock()
        .await
        .observe(tokio::time::Instant::now(), left(0), None);
    let listed = async |organization: &str| {
        let control = Backend(Arc::new(Implementation), true, Some(organization.into()));
        let local = control.accounts(shared);
        control
            .issues(shared, &local[0], None, None, true)
            .await
            .map(|rows| rows.len())
    };
    assert!(matches!(listed("org").await, Ok(1)));
    assert!(matches!(
        listed("other").await,
        Err(Trouble::RateLimited { .. })
    ));
}
/// Verifies a refused list with no cached rows tells the agent how long the
/// instance asked it to wait, more than an hour too.
#[tokio::test(start_paused = true)]
async fn refused_control_list_without_cached_rows_gives_the_retry_interval() {
    let fake = fake().await;
    fake.without_rate_headers();
    let fixture = Fixture::with_config(|_| {}).await;
    let shared = &fixture.shared;
    connect(shared, &fake).await;
    let control = Backend(Arc::new(Implementation), true, None);
    let local = control.accounts(shared);
    for asked in [90, 7200] {
        fake.fail(ensemblr_kaneo::fake::Failure::RateLimitedFor(asked));
        let refused = control.issues(shared, &local[0], None, None, true).await;
        let Err(Trouble::RateLimited {
            retry_after_s: Some(told),
        }) = refused
        else {
            panic!("{:?}", refused.map(|rows| rows.len()));
        };
        assert!((asked - 60..=asked).contains(&told), "{told} of {asked}");
        pass(&fake, asked).await;
    }
}
/// Verifies a list refused during a backoff already running, with no cached
/// rows, tells the agent what is left of it.
#[tokio::test(start_paused = true)]
async fn control_list_during_a_backoff_gives_the_time_left() {
    let fake = fake().await;
    let fixture = Fixture::with_config(|_| {}).await;
    let shared = &fixture.shared;
    let account = connect(shared, &fake).await;
    call::lane(shared, account).lock().await.refused(
        tokio::time::Instant::now(),
        Some(std::time::Duration::from_mins(3)),
    );
    tokio::time::advance(std::time::Duration::from_secs(10)).await;
    let control = Backend(Arc::new(Implementation), true, None);
    let local = control.accounts(shared);
    let refused = control.issues(shared, &local[0], None, None, true).await;
    assert!(
        matches!(
            refused,
            Err(Trouble::RateLimited {
                retry_after_s: Some(170)
            })
        ),
        "{:?}",
        refused.map(|rows| rows.len())
    );
}
/// Verifies a cached row names the user its account signed in as.
#[tokio::test]
async fn a_kaneo_row_names_its_accounts_viewer() {
    let fake = fake().await;
    let fixture = Fixture::new().await;
    let shared = &fixture.shared;
    let account = connect(shared, &fake).await;
    sync::refresh(shared, account, true).await.unwrap();
    let viewers: Vec<_> = backlog(shared).into_iter().map(|row| row.viewer).collect();
    assert_eq!(viewers, [Some("user".to_owned())]);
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
        |_| Ok(()),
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
    let result = ask_to_connect(&fixture.shared, &fake, KaneoCredentialKind::ApiKey).await;
    assert!(result.is_err());
    assert_eq!(accounts::all(&fixture.shared).len(), 0);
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
    assert_eq!(count(&fake, "GET /task/issue"), 2);
    fake.fail(ensemblr_kaneo::fake::Failure::RateLimited);
    assert!(
        call::request::<serde_json::Value>(&fixture.shared, account, "GET", "/task/issue", None)
            .await
            .is_err()
    );
    assert_eq!(count(&fake, "GET /task/issue"), 3);
}

/// Verifies a control call names a Kaneo organization by its id or its slug.
#[tokio::test]
async fn control_ops_take_an_organization_by_id_or_slug() {
    use crate::control::ops::workspace::run;
    use ensemblr_control::{Op, OpArgs, args};

    let fake = fake().await;
    fake.set(
        "/workspace",
        json!([{"id":"org","name":"Organization","slug":"acme","createdAt":"2026-01-01"}]),
    );
    let fixture = Fixture::with_config(|_| {}).await;
    let shared = &fixture.shared;
    let account = connect(shared, &fake).await;
    sync::refresh(shared, account, true).await.unwrap();
    let origin = fixture.root(ensemblr_core::modes::SessionModes::OFF);
    for (organization, status) in [("org", "ok"), ("acme", "ok"), ("other", "not-found")] {
        let arguments = json!({"organization": organization});
        let Ok(OpArgs::Workspace(parsed)) = args::parse(Op::KaneoGetMetadata, arguments) else {
            panic!("kaneoGetMetadata takes an organization");
        };
        let reply = run(shared, &origin, parsed).await.unwrap();
        assert_eq!(reply["status"], status, "{organization}: {reply}");
    }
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
        .records_mut()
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
    accounts::delete(shared, account, |_| Ok(())).unwrap();
    let linked = LinkedIssue {
        url: "http://example.test/issue".into(),
        tracker,
    };
    assert_eq!(
        Implementation.close_out(shared, &linked).await,
        Err(ensemblr_core::review::merge::UnconnectedTracker::Kaneo)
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
    use crate::control::ops::workspace::trackers::{Change, NewIssue};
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
        parent_id: None,
        duplicate_of: None,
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

/// Verifies a duplicate is linked before it moves to the Duplicate column, and
/// that a refused link leaves it where it was.
#[tokio::test]
async fn a_duplicate_is_linked_before_it_moves_and_stays_when_the_link_is_refused() {
    use crate::control::ops::workspace::trackers::Change;
    for refused in [false, true] {
        let fake = fake().await;
        fake.set("/column/project", json!([
            {"id":"todo","projectId":"project","name":"To do","slug":"to-do","position":0,"isFinal":false,"createdAt":"x","updatedAt":"x"},
            {"id":"twin","projectId":"project","name":"Duplicate","slug":"duplicate","position":1,"isFinal":false,"createdAt":"x","updatedAt":"x"}
        ]));
        let fixture = Fixture::with_config(|_| {}).await;
        let shared = &fixture.shared;
        let account = connect(shared, &fake).await;
        sync::refresh(shared, account, true).await.unwrap();
        if refused {
            fake.drop_operation("POST", "/task-relation");
        }
        let before = fake.requests().len();
        let change = Change {
            state_id: Some("twin".into()),
            duplicate_of: Some("original".into()),
            ..Change::default()
        };

        let moved = Implementation
            .update(shared, account.into(), "issue", &change)
            .await;

        let writes: Vec<String> = fake.requests()[before..]
            .iter()
            .filter(|request| !request.starts_with("GET "))
            .cloned()
            .collect();
        let column = fake.column_of("issue");
        if refused {
            assert!(moved.is_err(), "{moved:?}");
            assert_eq!(writes, ["POST /task-relation"]);
            assert_eq!(column.as_deref(), Some("to-do"));
        } else {
            assert!(moved.is_ok(), "{moved:?}");
            assert_eq!(writes, ["POST /task-relation", "PATCH /task/issue"]);
            assert_eq!(column.as_deref(), Some("duplicate"));
        }
    }
}

/// Verifies the five-minute full-sync boundary overrides a recent delta with paused Tokio time.
#[tokio::test(start_paused = true)]
async fn full_sync_staleness_is_five_minutes() {
    let fake = fake().await;
    let fixture = Fixture::with_config(|_| {}).await;
    let account = connect(&fixture.shared, &fake).await;
    sync::refresh(&fixture.shared, account, true).await.unwrap();
    let count = || count(&fake, "GET /openapi");
    let before = count();
    pass(&fake, 299).await;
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

/// Reads a due date and deferred Markdown through the account contract.
#[tokio::test]
async fn kaneo_due_date_and_deferred_description() {
    let fake = fake().await;
    fake.set("/task/issue", json!({"id":"issue","projectId":"project","number":1,"title":"Fix the bug","status":"to-do","priority":"high","descriptionDeferred":true,"dueDate":"2026-12-31","createdAt":"2026-01-01"}));
    fake.set(
        "/task/issue/description",
        json!({"content":"## Deferred Markdown"}),
    );
    let fixture = Fixture::with_config(|_| {}).await;
    let account = connect(&fixture.shared, &fake).await;
    let detail = TrackerRegistry::account(account.into())
        .issue(
            &fixture.shared,
            Some(account.into()),
            "issue",
            ReadDepth::Detail,
        )
        .await
        .unwrap()
        .wire
        .unwrap();
    assert_eq!(detail.due_date.as_deref(), Some("2026-12-31"));
    assert_eq!(detail.description.as_deref(), Some("## Deferred Markdown"));
}

#[tokio::test]
async fn a_kaneo_issue_is_ready_by_its_own_status_in_whatever_project_it_is() {
    let fixture = Fixture::new().await;
    let shared = &fixture.shared;
    let fake = fake().await;
    connect(shared, &fake).await;
    let task = |project: &str, status: &str| {
        json!({"id":"issue","projectId":project,"number":1,"title":"Fix the bug",
            "status":status,"priority":"high","createdAt":"2026-01-01"})
    };
    let column = |slug: &str, is_final: bool| {
        json!({"id":format!("{slug}-id"),"projectId":"moved","name":format!("Now {slug}"),
            "slug":slug,"position":0,"isFinal":is_final,"createdAt":"x","updatedAt":"x"})
    };
    fake.set(
        "/column/moved",
        json!([column("ready", false), column("done", true)]),
    );
    let ready = async |organization: &str, marker: &str| {
        let issue = KaneoIssueRef {
            organization: KaneoOrganizationId::new(organization),
            issue: KaneoIssueId::new("issue"),
            key: "KAN-1".to_owned(),
            project: KaneoProjectId::new("project"),
        };
        carries_marker(shared, &issue, |name| name == marker).await
    };

    fake.set("/task/issue", task("moved", "ready"));
    let before = fake.requests().len();
    assert_eq!(ready("org", "ready").await, Some(true));
    let asked = fake.requests()[before..].to_vec();
    assert_eq!(asked, ["GET /task/issue", "GET /column/moved"]);
    assert_eq!(ready("org", "Now ready").await, Some(true));
    assert_eq!(ready("org", "done").await, Some(false));
    assert_eq!(ready("elsewhere", "ready").await, None);

    fake.set("/task/issue", task("moved", "done"));
    assert_eq!(ready("org", "done").await, Some(false), "it is over");
    fake.set("/task/issue", task("moved", "planned"));
    assert_eq!(ready("org", "planned").await, Some(true));
    fake.set("/task/issue", task("moved", "archived"));
    assert_eq!(ready("org", "archived").await, Some(false));
    fake.set("/task/issue", task("unread", "ready"));
    assert_eq!(ready("org", "ready").await, None);
}

#[tokio::test]
async fn an_issue_two_kaneo_accounts_match_is_left_open_for_want_of_one() {
    let fixture = Fixture::new().await;
    let shared = &fixture.shared;
    let (first, second) = (fake().await, fake().await);
    connect(shared, &first).await;
    connect(shared, &second).await;
    let linked = LinkedIssue {
        url: "http://example.test/issue".into(),
        tracker: Tracker::Kaneo(Box::new(KaneoIssueRef {
            organization: KaneoOrganizationId::new("org"),
            issue: KaneoIssueId::new("issue"),
            key: "KAN-1".into(),
            project: KaneoProjectId::new("project"),
        })),
    };

    assert_eq!(Implementation.accounts(shared).len(), 2);
    assert_eq!(
        Implementation.close_out(shared, &linked).await,
        Err(ensemblr_core::review::merge::UnconnectedTracker::Kaneo)
    );
}

#[tokio::test]
async fn terminal_column_choices_are_closed_even_without_a_final_flag() {
    let fixture = Fixture::new().await;
    let shared = &fixture.shared;
    let fake = fake().await;
    let column = |id: &str, name: &str, is_final: bool| {
        json!({"id":id,"projectId":"project","name":name,"slug":id,"position":0,
            "isFinal":is_final,"createdAt":"x","updatedAt":"x"})
    };
    fake.set(
        "/column/project",
        json!([
            column("done", "Done", false),
            column("shipped", "Shipped", true),
            column("canceled", "Canceled", false)
        ]),
    );
    fake.set(
        "/task/issue",
        json!({"id":"issue","projectId":"project","number":1,"title":"Fix the bug",
            "status":"done","priority":"high","createdAt":"2026-01-01"}),
    );
    let account = connect(shared, &fake).await;

    let request = R::IssueMetadata {
        account: Some(account.into()),
        force: true,
    };
    let answer = crate::integrations::handle(shared, request).await.unwrap();
    let Response::Integrations(IntegrationsResponse::IssueMetadata { metadata }) = answer else {
        panic!("expected the metadata")
    };
    let closed: Vec<(&str, bool)> = metadata.containers[0]
        .states
        .iter()
        .map(|state| (state.name.as_str(), state.closed))
        .collect();
    assert_eq!(
        closed,
        [("Done", true), ("Shipped", true), ("Canceled", true)]
    );

    let links = crate::integrations::links::Links {
        kaneo: Some(vec![crate::integrations::links::tests::container(
            "project",
        )]),
        ..Default::default()
    };
    let ask = crate::integrations::trackers::ready::Ask {
        marker: "Done",
        links: &links,
    };
    let found = ready::ready(shared, &ask).await;
    let picked: Vec<&str> = found
        .issues
        .iter()
        .map(|issue| issue.identifier.as_str())
        .collect();
    assert_eq!(picked, ["KAN-1"]);
}
