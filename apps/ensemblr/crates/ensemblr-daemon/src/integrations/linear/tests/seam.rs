//! The account contract, parameterized by its Tracker implementation.

use std::time::{Duration, Instant};

use ensemblr_core::integrations::TrackerAccountRef;
use ensemblr_core::review::merge::IssueCloseOut;
use ensemblr_linear::fake::Failure as FakeFailure;
use ensemblr_protocol::{LinearScope, TrackerSource};

use super::*;
use crate::integrations::tracker::{IssueFilter, ReadDepth, TrackerAccounts, TrackerRegistry};

/// Returns the implementations that exercise this shared account contract.
fn implementations() -> Vec<&'static dyn TrackerAccounts> {
    vec![TrackerRegistry::account(TrackerAccountRef::Linear(
        "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6e".parse().unwrap(),
    ))]
}

/// Checks account resolution, merged failures and notices for `implementation`.
async fn accounts_contract(implementation: &dyn TrackerAccounts) {
    let (fake, fixture) = world().await;
    let shared = &fixture.shared;
    assert_eq!(
        implementation.check(shared),
        vec![ensemblr_core::setup::CheckProblem::LinearNotConnected]
    );
    let acme = sign_in(shared, &fake, "org-a").await;
    sign_in(shared, &fake, "org-b").await;
    assert_eq!(implementation.accounts(shared).len(), 2);
    assert!(matches!(
        implementation
            .issue(shared, None, "ENG-1", ReadDepth::Detail)
            .await,
        Err(Failure::Integrations(
            IntegrationsFailure::LinearAmbiguousAccount { .. }
        ))
    ));
    let linked = linked("org-a", "a-1", "ENG-1", "team-a");
    assert_eq!(
        implementation.account_for(shared, &linked.tracker),
        Some(TrackerAccountRef::Linear(acme))
    );
    let mut feed = follow(shared);
    fake.fail("org-b", FakeFailure::Http500);
    let result = implementation
        .issues(shared, &IssueFilter::default(), Some(true), false)
        .await
        .unwrap();
    assert_eq!(result.rows.len(), 2);
    assert_eq!(result.notices.len(), 1);
    assert!(
        notices(&mut feed)
            .iter()
            .any(|notice| matches!(notice, IntegrationsNotice::LinearNarrowed { .. }))
    );
}

/// Checks the five-minute full-sync gate and comment paging for `implementation`.
async fn reads_contract(implementation: &dyn TrackerAccounts) {
    let (fake, fixture) = world().await;
    let shared = &fixture.shared;
    let account = sign_in(shared, &fake, "org-a").await;
    implementation
        .refresh(shared, LinearScope::Unstarted, true)
        .await;
    let full = || {
        fake.requests()
            .iter()
            .filter(|request| request.operation.as_deref() == Some("IssuesPage"))
            .count()
    };
    let before = full();
    set_scope_age(shared, account, Duration::from_secs(299));
    implementation
        .refresh(shared, LinearScope::Unstarted, false)
        .await;
    assert_eq!(full(), before);
    set_scope_age(shared, account, Duration::from_secs(301));
    implementation
        .refresh(shared, LinearScope::Unstarted, false)
        .await;
    assert_eq!(full(), before + 1);
    fake.comment_on("a-1", 170);
    let comments = implementation
        .comments(shared, TrackerAccountRef::Linear(account), "ENG-1")
        .await
        .unwrap();
    assert_eq!(comments.len(), 170);
    assert_eq!(comments.last().unwrap().body, "170");
}

/// Sets `account`'s cached scope in `shared` to elapsed `age`; returns nothing.
fn set_scope_age(shared: &Shared, account: LinearAccountId, age: Duration) {
    crate::state::lock(&shared.integrations.linear.synced).insert(
        (account, LinearScope::Unstarted),
        Some(Instant::now().checked_sub(age).unwrap()),
    );
}

/// Checks cached directives with the network unavailable and terminal close-out for `implementation`.
async fn lifecycle_contract(implementation: &dyn TrackerAccounts) {
    let (fake, fixture) = world().await;
    let shared = &fixture.shared;
    let account = sign_in(shared, &fake, "org-a").await;
    implementation
        .refresh(shared, LinearScope::Unstarted, true)
        .await;
    let origin = fixture.root(SessionModes::OFF);
    let linked = linked("org-a", "a-1", "ENG-1", "team-a");
    {
        let mut records = shared.state.records();
        records
            .workspaces
            .get_mut(&fixture.workspace)
            .unwrap()
            .workspace
            .source = Source::Issue {
            title: "Work on ENG-1".into(),
            url: linked.url.clone(),
            tracker: linked.tracker.clone(),
        };
    }
    let expected = directive(
        shared,
        origin.session().unwrap(),
        &facts(Role::Root, false),
        None,
    );
    drop(fake);
    assert_eq!(
        implementation.directive(
            shared,
            origin.session().unwrap(),
            &facts(Role::Root, false),
            None
        ),
        expected
    );
    assert!(expected.is_some());
    assert!(
        implementation
            .freshness(shared)
            .iter()
            .any(|source| source.source == TrackerSource::Linear { account })
    );
}

/// Checks completed and canceled issues remain untouched by `implementation`.
async fn terminal_contract(implementation: &dyn TrackerAccounts) {
    for state in ["completed", "canceled"] {
        let (fake, fixture) = world().await;
        let shared = &fixture.shared;
        sign_in(shared, &fake, "org-a").await;
        fake.seed(org(
            "org-a",
            "Acme",
            "team-a",
            vec![issue("a-1", "ENG-1", "team-a", state, 1)],
        ));
        let linked = linked("org-a", "a-1", "ENG-1", "team-a");
        assert_eq!(
            implementation.close_out(shared, &linked).await,
            IssueCloseOut::AlreadyDone
        );
        assert!(
            fake.requests()
                .iter()
                .all(|request| request.operation.as_deref() != Some("IssueUpdate"))
        );
    }
}

/// Checks tool create and update guardrails over `implementation`'s account data.
async fn writes_contract(implementation: &'static dyn TrackerAccounts) {
    let (fake, fixture) = world().await;
    let shared = &fixture.shared;
    let account = sign_in(shared, &fake, "org-a").await;
    shared
        .control
        .policy
        .workspace
        .linear
        .connect(Arc::new(implementation));
    let origin = fixture.root(SessionModes::OFF);
    let new = json!({"teamId":"team-a", "title":"A new thing", "stateId":"team-a-backlog"});
    assert_eq!(
        run(shared, &origin, Op::LinearCreateIssue, new).await["status"],
        "refused"
    );
    assert_eq!(
        run(shared, &origin, Op::LinearListIssues, json!({})).await["status"],
        "ok"
    );
    run(shared, &origin, Op::LinearGetMetadata, json!({})).await;
    let new_started =
        json!({"teamId":"team-a", "title":"A new thing", "stateId":"team-a-in-review"});
    assert_eq!(
        run(shared, &origin, Op::LinearCreateIssue, new_started).await["status"],
        "refused"
    );
    for state in ["team-a-done", "team-a-canceled", "unknown-state"] {
        let patch = json!({"issueId":"ENG-1", "accountId":account.to_string(), "stateId":state});
        assert_eq!(
            run(shared, &origin, Op::LinearUpdateIssue, patch).await["status"],
            "refused"
        );
    }
    assert!(fake.requests().iter().all(|request| !matches!(
        request.operation.as_deref(),
        Some("IssueCreate" | "IssueUpdate")
    )));
    allowed_writes(shared, &origin, account, &fake).await;
}

/// Creates and updates through `shared`'s guarded seam for `origin` and `account`, checking `fake`; returns nothing.
async fn allowed_writes(
    shared: &Arc<Shared>,
    origin: &Origin,
    account: LinearAccountId,
    fake: &FakeLinear,
) {
    let new =
        json!({"teamId":"team-a", "title":"Routed through the seam", "stateId":"team-a-backlog"});
    let created = run(shared, origin, Op::LinearCreateIssue, new).await;
    assert_eq!(created["status"], "ok", "{created}");
    let id = created["issue"]["id"].as_str().unwrap();
    assert!(matches!(
        fake.state_of(id).as_deref(),
        Some("triage" | "backlog" | "unstarted")
    ));
    let patch =
        json!({"issueId":id, "accountId":account.to_string(), "stateId":"team-a-in-review"});
    let updated = run(shared, origin, Op::LinearUpdateIssue, patch).await;
    assert_eq!(updated["status"], "ok", "{updated}");
    assert_eq!(updated["issue"]["id"], id);
    assert_eq!(fake.state_of(id).as_deref(), Some("started"));
}

/// Runs the shared contract on every supplied implementation; takes no inputs and returns nothing.
#[tokio::test(flavor = "multi_thread")]
async fn every_implementation_obeys_the_account_contract() {
    for implementation in implementations() {
        accounts_contract(implementation).await;
        reads_contract(implementation).await;
        lifecycle_contract(implementation).await;
        terminal_contract(implementation).await;
        writes_contract(implementation).await;
    }
}

/// A closer whose distinct outcome identifies the selected port.
#[derive(Debug)]
struct NamedCloser(IssueCloseOut);

impl crate::review::merge::LinkedIssueCloser for NamedCloser {
    /// Returns this port's outcome for `_issue` and `_shared`, without I/O.
    fn complete<'a>(
        &'a self,
        _shared: &'a Arc<Shared>,
        _issue: &'a LinkedIssue,
    ) -> crate::review::merge::Closing<'a> {
        let outcome = self.0;
        Box::pin(async move { outcome })
    }
}

/// Checks all four tracker routes, including Other's no-op; takes no inputs and returns nothing.
#[tokio::test(flavor = "multi_thread")]
async fn the_registry_routes_each_linked_issue_to_its_closer() {
    let (_fake, fixture) = world().await;
    let github = Arc::new(NamedCloser(IssueCloseOut::Closed));
    let gitlab = Arc::new(NamedCloser(IssueCloseOut::AlreadyDone));
    let accounts = Arc::new(NamedCloser(IssueCloseOut::NoLinkedIssue));
    let linear = linked("org-a", "a-1", "ENG-1", "team-a").tracker;
    for (tracker, expected) in [
        (linear, IssueCloseOut::NoLinkedIssue),
        (Tracker::Github { number: 1 }, IssueCloseOut::Closed),
        (Tracker::Gitlab { iid: 1 }, IssueCloseOut::AlreadyDone),
        (Tracker::Other, IssueCloseOut::Failed),
    ] {
        let issue = LinkedIssue {
            url: "https://example.test/issue/1".into(),
            tracker,
        };
        let closer = TrackerRegistry::closer(
            &issue.tracker,
            github.clone(),
            gitlab.clone(),
            accounts.clone(),
        );
        assert_eq!(closer.complete(&fixture.shared, &issue).await, expected);
    }
}

/// Preserves raw workflow ids and upstream metadata truncation through each implementation's read seam.
#[tokio::test(flavor = "multi_thread")]
async fn control_reads_keep_workflow_ids_and_metadata_truncation() {
    for implementation in implementations() {
        let (fake, fixture) = world().await;
        let shared = &fixture.shared;
        let account = sign_in(shared, &fake, "org-a").await;
        let account = TrackerAccountRef::Linear(account);
        let detail = implementation
            .issue(shared, Some(account), "ENG-1", ReadDepth::Detail)
            .await
            .unwrap();
        assert_eq!(detail.control.state_id, "team-a-todo");
        assert!(detail.wire.is_some());
        fake.more_labels("org-a");
        let metadata = implementation
            .metadata(shared, account, true)
            .await
            .unwrap();
        assert!(metadata.control.truncated);
        assert!(metadata.wire.is_some());
        let filter = IssueFilter {
            account: Some(account),
            control: true,
            ..IssueFilter::default()
        };
        let listed = implementation
            .issues(shared, &filter, Some(true), true)
            .await
            .unwrap();
        assert_eq!(listed.control_rows.len(), 2);
        assert!(
            listed
                .control_rows
                .iter()
                .any(|issue| issue.id == "a-1" && issue.state_id == "team-a-todo")
        );
    }
}
