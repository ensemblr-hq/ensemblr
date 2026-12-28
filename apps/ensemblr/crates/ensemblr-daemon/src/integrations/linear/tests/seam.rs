//! The account contract, parameterized by its Tracker implementation.

use std::time::{Duration, Instant};

use ensemblr_core::integrations::TrackerAccountRef;
use ensemblr_core::review::merge::IssueCloseOut;
use ensemblr_linear::fake::Failure as FakeFailure;
use ensemblr_protocol::{IssueScope, TrackerSource};

use super::*;
use crate::integrations::tracker::{IssueFilter, ReadDepth, TrackerAccounts, TrackerRegistry};

mod fixture;
mod parents;
use fixture::{Case, Fake};
/// Returns every fixture case that exercises the original shared account contract.
fn implementations() -> [Case; 2] {
    [Case::Linear, Case::Kaneo]
}

/// Checks account resolution, merged failures and notices for `implementation`.
async fn accounts_contract(case: Case) {
    let implementation = case.implementation();
    let (fake, fixture) = case.world().await;
    let shared = &fixture.shared;
    assert_eq!(implementation.check(shared), vec![case.missing()]);
    let acme = case.sign_in(shared, &fake, "org-a").await;
    case.sign_in(shared, &fake, "org-b").await;
    assert_eq!(implementation.accounts(shared).len(), 2);
    assert!(
        case.ambiguous(
            &implementation
                .issue(shared, None, "ENG-1", ReadDepth::Detail)
                .await
        )
    );
    let linked = case.linked();
    assert_eq!(
        implementation.account_for(shared, &linked.tracker),
        Some(acme)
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
            .any(|notice| case.narrowed(notice))
    );
}

/// Checks the five-minute full-sync gate and comment paging for `implementation`.
async fn reads_contract(case: Case) {
    let implementation = case.implementation();
    let (fake, fixture) = case.world().await;
    let shared = &fixture.shared;
    let account = case.sign_in(shared, &fake, "org-a").await;
    implementation
        .refresh(shared, IssueScope::Unstarted, true)
        .await;
    let full = || {
        fake.requests()
            .iter()
            .filter(|request| request.operation.as_deref() == Some("IssuesPage"))
            .count()
    };
    let before = full();
    case.age(shared, account, Duration::from_secs(299)).await;
    implementation
        .refresh(shared, IssueScope::Unstarted, false)
        .await;
    assert_eq!(full(), before);
    case.age(shared, account, Duration::from_secs(301)).await;
    implementation
        .refresh(shared, IssueScope::Unstarted, false)
        .await;
    assert_eq!(full(), before + 1);
    fake.comment_on("a-1", 170);
    let comments = implementation
        .comments(shared, account, "ENG-1")
        .await
        .unwrap();
    assert_eq!(comments.len(), 170);
    assert_eq!(comments.last().unwrap().body, "170");
}

/// Sets `account`'s cached scope in `shared` to elapsed `age`; returns nothing.
fn set_scope_age(shared: &Shared, account: LinearAccountId, age: Duration) {
    crate::state::lock(&shared.integrations.linear.synced).insert(
        (account, IssueScope::Unstarted),
        Some(Instant::now().checked_sub(age).unwrap()),
    );
}

/// Checks cached directives with the network unavailable and terminal close-out for `implementation`.
async fn lifecycle_contract(case: Case) {
    let implementation = case.implementation();
    let (fake, fixture) = case.world().await;
    let shared = &fixture.shared;
    let account = case.sign_in(shared, &fake, "org-a").await;
    implementation
        .refresh(shared, IssueScope::Unstarted, true)
        .await;
    let origin = fixture.root(SessionModes::OFF);
    let linked = case.linked();
    {
        let mut records = shared.state.records_mut();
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
    let expected = implementation.directive(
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
            .any(|source| source.source == case.source(account))
    );
}

/// Checks completed and canceled issues remain untouched by `implementation`.
async fn terminal_contract(case: Case) {
    let implementation = case.implementation();
    for state in ["completed", "canceled"] {
        let (fake, fixture) = case.world().await;
        let shared = &fixture.shared;
        case.sign_in(shared, &fake, "org-a").await;
        fake.seed(org(
            "org-a",
            "Acme",
            "team-a",
            vec![issue("a-1", "ENG-1", "team-a", state, 1)],
        ));
        let linked = case.linked();
        assert_eq!(
            implementation.close_out(shared, &linked).await,
            Ok(IssueCloseOut::AlreadyDone)
        );
        assert!(
            fake.requests()
                .iter()
                .all(|request| request.operation.as_deref() != Some("IssueUpdate"))
        );
    }
}

/// Checks tool create and update guardrails over `implementation`'s account data.
async fn writes_contract(case: Case) {
    let implementation = case.implementation();
    let (fake, fixture) = case.world().await;
    let shared = &fixture.shared;
    let account = case.sign_in(shared, &fake, "org-a").await;
    shared
        .control
        .policy
        .workspace
        .linear
        .connect(Arc::clone(&implementation));
    shared
        .control
        .policy
        .workspace
        .kaneo
        .connect(implementation);
    let origin = fixture.root(SessionModes::OFF);
    let new = json!({"teamId":"team-a", "title":"A new thing", "stateId":"team-a-backlog"});
    assert_eq!(
        tracker_run(shared, &origin, Op::LinearCreateIssue, new).await["status"],
        "refused"
    );
    assert_eq!(
        tracker_run(shared, &origin, Op::LinearListIssues, json!({})).await["status"],
        "ok"
    );
    tracker_run(shared, &origin, Op::LinearGetMetadata, json!({})).await;
    let new_started =
        json!({"teamId":"team-a", "title":"A new thing", "stateId":"team-a-in-review"});
    assert_eq!(
        tracker_run(shared, &origin, Op::LinearCreateIssue, new_started).await["status"],
        "refused"
    );
    for state in ["team-a-done", "team-a-canceled", "unknown-state"] {
        let patch = json!({"issueId":"ENG-1", "accountId":account.to_string(), "stateId":state});
        assert_eq!(
            tracker_run(shared, &origin, Op::LinearUpdateIssue, patch).await["status"],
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
    account: TrackerAccountRef,
    fake: &Fake,
) {
    let new =
        json!({"teamId":"team-a", "title":"Routed through the seam", "stateId":"team-a-backlog"});
    let created = tracker_run(shared, origin, Op::LinearCreateIssue, new).await;
    assert_eq!(created["status"], "ok", "{created}");
    let id = created["issue"]["id"].as_str().unwrap();
    assert!(matches!(
        fake.state_of(id).as_deref(),
        Some("triage" | "backlog" | "unstarted")
    ));
    let patch =
        json!({"issueId":id, "accountId":account.to_string(), "stateId":"team-a-in-review"});
    let updated = tracker_run(shared, origin, Op::LinearUpdateIssue, patch).await;
    assert_eq!(updated["status"], "ok", "{updated}");
    assert_eq!(updated["issue"]["id"], id);
    assert_eq!(fake.state_of(id).as_deref(), Some("started"));
}

/// Runs the shared contract on every supplied implementation; takes no inputs and returns nothing.
#[tokio::test(flavor = "multi_thread")]
async fn every_implementation_obeys_the_account_contract() {
    for case in implementations() {
        accounts_contract(case).await;
        reads_contract(case).await;
        lifecycle_contract(case).await;
        terminal_contract(case).await;
        writes_contract(case).await;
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
        Box::pin(async move { Ok(outcome) })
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
        (
            Tracker::Github {
                number: 1,
                id: None,
            },
            IssueCloseOut::Closed,
        ),
        (
            Tracker::Gitlab { iid: 1, id: None },
            IssueCloseOut::AlreadyDone,
        ),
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
        assert_eq!(closer.complete(&fixture.shared, &issue).await, Ok(expected));
    }
}

/// Preserves raw workflow ids and upstream metadata truncation through each implementation's read seam.
#[tokio::test(flavor = "multi_thread")]
async fn control_reads_keep_workflow_ids_and_metadata_truncation() {
    for case in implementations() {
        let implementation = case.implementation();
        let (fake, fixture) = case.world().await;
        let shared = &fixture.shared;
        let account = case.sign_in(shared, &fake, "org-a").await;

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

/// Returns a fake, daemon fixture, proxy task and lookup counter for data-less `BAD_USER_INPUT` replies.
async fn invalid_input_world() -> (
    FakeLinear,
    Fixture,
    tokio::task::JoinHandle<()>,
    Arc<std::sync::atomic::AtomicUsize>,
) {
    let fake = FakeLinear::start().await.unwrap();
    fake.seed(org(
        "org-a",
        "Acme",
        "team-a",
        vec![issue("a-1", "ENG-1", "team-a", "unstarted", 1)],
    ));
    fake.seed(org(
        "org-b",
        "Bolt",
        "team-b",
        vec![issue("b-1", "ENG-1", "team-b", "unstarted", 2)],
    ));
    let endpoints = fake.endpoints();
    let upstream = endpoints
        .graphql
        .strip_prefix("http://")
        .unwrap()
        .strip_suffix("/graphql")
        .unwrap()
        .to_owned();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let graphql = format!("http://{}/graphql", listener.local_addr().unwrap());
    let lookups = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let counted = Arc::clone(&lookups);
    let task = tokio::spawn(async move {
        loop {
            let (stream, _) = listener.accept().await.unwrap();
            let upstream = upstream.clone();
            let counted = Arc::clone(&counted);
            tokio::spawn(async move { invalid_input_request(stream, &upstream, &counted).await });
        }
    });
    let fixture = Fixture::with_config(|config| {
        config.integrations.linear = Some(ensemblr_linear::Endpoints {
            graphql,
            ..endpoints
        });
    })
    .await;
    (fake, fixture, task, lookups)
}

/// Reads one HTTP request from `stream`, returning the stream, headers and complete JSON body.
async fn input_request(stream: tokio::net::TcpStream) -> (tokio::net::TcpStream, String, Vec<u8>) {
    use tokio::io::{AsyncBufReadExt, AsyncReadExt};
    let mut reader = tokio::io::BufReader::new(stream);
    let mut headers = String::new();
    loop {
        let mut line = String::new();
        assert_ne!(reader.read_line(&mut line).await.unwrap(), 0);
        if line == "\r\n" {
            break;
        }
        headers.push_str(&line);
    }
    let length = headers
        .lines()
        .filter_map(|line| line.split_once(':'))
        .find(|(name, _)| name.eq_ignore_ascii_case("content-length"))
        .unwrap()
        .1
        .trim()
        .parse::<usize>()
        .unwrap();
    let mut body = vec![0; length];
    reader.read_exact(&mut body).await.unwrap();
    (reader.into_inner(), headers, body)
}

/// Counts `lookups` and injects invalid replies on `stream` for BAD-1 and the first ENG-1 lookup; forwards other requests to `upstream`.
async fn invalid_input_request(
    stream: tokio::net::TcpStream,
    upstream: &str,
    lookups: &std::sync::atomic::AtomicUsize,
) {
    use std::sync::atomic::Ordering;
    use tokio::io::AsyncWriteExt;
    let (mut stream, headers, body) = input_request(stream).await;
    let request: Value = serde_json::from_slice(&body).unwrap();
    let invalid = request["variables"]["id"] == "BAD-1"
        || (request["operationName"] == "IssueLookup"
            && request["variables"]["id"] == "ENG-1"
            && lookups.fetch_add(1, Ordering::SeqCst) == 0);
    if invalid {
        let body =
            r#"{"errors":[{"message":"Invalid issue id","extensions":{"code":"BAD_USER_INPUT"}}]}"#;
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        stream.write_all(response.as_bytes()).await.unwrap();
    } else {
        let headers = headers
            .lines()
            .filter(|line| !line.to_ascii_lowercase().starts_with("connection:"))
            .collect::<Vec<_>>()
            .join("\r\n");
        let mut forwarded = tokio::net::TcpStream::connect(upstream).await.unwrap();
        forwarded
            .write_all(format!("{headers}\r\nConnection: close\r\n\r\n").as_bytes())
            .await
            .unwrap();
        forwarded.write_all(&body).await.unwrap();
        tokio::io::copy(&mut forwarded, &mut stream).await.unwrap();
    }
}

/// Treats data-less invalid lightweight reads as misses while preserving detail reads' existing not-found result.
#[tokio::test(flavor = "multi_thread")]
async fn invalid_lightweight_lookup_is_a_miss_and_detail_behavior_is_preserved() {
    let (fake, fixture, proxy, _) = invalid_input_world().await;
    let shared = &fixture.shared;
    let account = sign_in(shared, &fake, "org-a").await;
    let origin = fixture.root(SessionModes::OFF);
    let reply = run(
        shared,
        &origin,
        Op::LinearCreateComment,
        json!({"issueId":"BAD-1", "commentBody":"Missing"}),
    )
    .await;
    assert_eq!(reply["status"], "not-found");
    let detail = super::super::Implementation
        .issue(
            shared,
            Some(TrackerAccountRef::Linear(account)),
            "BAD-1",
            ReadDepth::Detail,
        )
        .await;
    assert!(matches!(
        detail,
        Err(Failure::Integrations(
            IntegrationsFailure::LinearNotFound { .. }
        ))
    ));
    proxy.abort();
}

/// Continues account resolution after a data-less invalid lookup so a later account may receive the comment.
#[tokio::test(flavor = "multi_thread")]
async fn invalid_lightweight_lookup_does_not_hide_another_accounts_match() {
    let (fake, fixture, proxy, lookups) = invalid_input_world().await;
    let shared = &fixture.shared;
    sign_in(shared, &fake, "org-a").await;
    sign_in(shared, &fake, "org-b").await;
    let origin = fixture.root(SessionModes::OFF);
    let reply = run(
        shared,
        &origin,
        Op::LinearCreateComment,
        json!({"issueId":"ENG-1", "commentBody":"Found in the other account"}),
    )
    .await;
    assert_eq!(reply["status"], "ok");
    assert_eq!(lookups.load(std::sync::atomic::Ordering::SeqCst), 2);
    assert_eq!(
        fake.requests()
            .iter()
            .filter(|request| request.operation.as_deref() == Some("CommentCreate"))
            .count(),
        1
    );
    proxy.abort();
}

/// Runs `op` with `arguments` for `origin` in `shared`, selecting the fixture's tracker tools.
/// Returns the guarded reply, preserving the shared contract assertions.
async fn tracker_run(shared: &Arc<Shared>, origin: &Origin, op: Op, arguments: Value) -> Value {
    let kaneo = !crate::integrations::kaneo::Implementation
        .accounts(shared)
        .is_empty();
    let (op, arguments) = if kaneo {
        let op = match op {
            Op::LinearListIssues => Op::KaneoListIssues,
            Op::LinearGetMetadata => Op::KaneoGetMetadata,
            Op::LinearCreateIssue => Op::KaneoCreateIssue,
            Op::LinearUpdateIssue => Op::KaneoUpdateIssue,
            _ => op,
        };
        let fields = arguments
            .as_object()
            .unwrap()
            .iter()
            .map(|(key, value)| (key.clone(), value.clone()))
            .chain(std::iter::once(("organization".to_owned(), json!("org-a"))))
            .collect();
        (op, Value::Object(fields))
    } else {
        (op, arguments)
    };
    run(shared, origin, op, arguments).await
}

#[tokio::test(flavor = "multi_thread")]
async fn a_duplicate_is_linked_before_it_moves() {
    use crate::control::ops::workspace::trackers::{Change, Trouble};
    for case in implementations() {
        let (fake, fixture) = case.world().await;
        fake.unpaced();
        let account = case.sign_in(&fixture.shared, &fake, "org-a").await;
        let implementation = case.implementation();
        let state = if matches!(case, Case::Linear) {
            "team-a-duplicate"
        } else {
            "done"
        };
        if matches!(case, Case::Linear) {
            let unlinked = Change {
                state_id: Some(state.into()),
                ..Change::default()
            };
            assert_eq!(
                implementation
                    .update(&fixture.shared, account, "a-2", &unlinked)
                    .await,
                Err(Trouble::InvalidRequest)
            );
        }
        let change = Change {
            duplicate_of: Some("a-1".into()),
            state_id: Some(state.into()),
            ..Change::default()
        };
        let before = relation_writes(&fake);
        let result = implementation
            .update(&fixture.shared, account, "a-2", &change)
            .await;
        assert!(result.is_ok(), "{result:?}");
        assert_eq!(relation_writes(&fake), before + 1);
        let result = implementation
            .update(&fixture.shared, account, "a-2", &change)
            .await;
        assert!(result.is_ok(), "{result:?}");
        assert_eq!(relation_writes(&fake), before + 1);
        let broken = Change {
            state_id: Some("missing-state".into()),
            ..change
        };
        let result = implementation
            .update(&fixture.shared, account, "a-2", &broken)
            .await;
        assert_eq!(result, Err(Trouble::DuplicateLinkedMoveFailed));
        assert_eq!(relation_writes(&fake), before + 1);
    }
}

/// Counts duplicate-relation writes recorded by `fake`, returning the total.
fn relation_writes(fake: &Fake) -> usize {
    match fake {
        Fake::Linear(fake) => fake
            .requests()
            .iter()
            .filter(|r| r.operation.as_deref() == Some("IssueRelationCreate"))
            .count(),
        Fake::Kaneo(pair) => pair
            .0
            .requests()
            .iter()
            .filter(|r| r.as_str() == "POST /task-relation")
            .count(),
    }
}
