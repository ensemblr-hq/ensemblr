//! Linear against the fake, inside the daemon: the tokens' place, a sync's
//! pruning (plan §4 test 6), phase 12's rules over the real backend (test
//! 10), the close-out (test 9), the directive and `getLinkedIssue`.

mod audit;
mod identify;
mod paging;
mod relay;
mod seam;
mod work_on_issue;

use ensemblr_core::review::merge::UnconnectedTracker;
use std::sync::Arc;
use std::time::Instant;

use ensemblr_control::{Op, Origin};
use ensemblr_core::Tracker;
use ensemblr_core::integrations::{
    LinearAccountId, LinearIssueId, LinearIssueRef, LinearOrganizationId, LinearTeamId,
    TrackerIssue,
};
use ensemblr_core::modes::SessionModes;
use ensemblr_core::review::merge::{IssueCloseOut, LinkedIssue};
use ensemblr_core::workspace::Source;
use ensemblr_linear::fake::{FakeLinear, Issue, Organization, org};
use ensemblr_policy::brief::{BriefFacts, Mechanism, WorktreeBrief};
use ensemblr_policy::{Role, Spelling};
use ensemblr_protocol::{
    Failure, IntegrationsFailure, IntegrationsNotice, IntegrationsRequest as R,
    IntegrationsResponse, IntegrationsUpdate, IssueScope, KeyringProblem, RequestId, Response,
    ServerFrame, Update,
};
use ensemblr_secrets::{Store, StoreError};
use serde_json::{Value, json};
use tokio::sync::mpsc;

use std::collections::HashSet;

use self::paging::backlog;
use super::close_out::complete;
use super::{accounts, directive, handle, sync, tokens};
use crate::control::ops::workspace::tests::fixture::Fixture;
use crate::integrations::local::keys;
use crate::outbox::{ConnectionId, Outbox, Subscriber};
use crate::shared::Shared;

/// An issue of `team`, unstarted unless `state` says.
fn issue(id: &str, identifier: &str, team: &str, state: &str, updated: u32) -> Issue {
    Issue {
        id: id.to_owned(),
        identifier: identifier.to_owned(),
        team_id: team.to_owned(),
        title: format!("Work on {identifier}"),
        state_type: state.to_owned(),
        state_name: None,
        project: None,
        priority: 2,
        updated_at: format!("2026-10-{:02}T00:00:00.000Z", updated % 28 + 1),
    }
}

/// The fake with Acme (`org-a`, team `team-a`) and Bolt (`org-b`,
/// `team-b`), both with an `ENG-1`, and a daemon reaching it.
pub(crate) async fn world() -> (FakeLinear, Fixture) {
    let fake = FakeLinear::start().await.unwrap();
    fake.seed(org(
        "org-a",
        "Acme",
        "team-a",
        vec![
            issue("a-1", "ENG-1", "team-a", "unstarted", 1),
            issue("a-2", "ENG-2", "team-a", "backlog", 2),
        ],
    ));
    fake.seed(org(
        "org-b",
        "Bolt",
        "team-b",
        vec![issue("b-1", "ENG-1", "team-b", "unstarted", 3)],
    ));
    let endpoints = fake.endpoints();
    let fixture = Fixture::with_config(|config| config.integrations.linear = Some(endpoints)).await;
    (fake, fixture)
}

/// Signs in to `organization` as the browser would.
pub(crate) async fn sign_in(
    shared: &Arc<Shared>,
    fake: &FakeLinear,
    organization: &str,
) -> LinearAccountId {
    fake.sign_in_to(organization);
    let since = Instant::now();
    let Ok(Response::Integrations(IntegrationsResponse::SignInStarted { attempt, url })) =
        handle(shared, R::LinearSignIn { relay: None }).await
    else {
        panic!("no sign-in");
    };
    let (signed, browsed) = tokio::join!(
        handle(shared, R::AwaitLinearSignIn { attempt }),
        fake.browse(&url)
    );
    assert_eq!(browsed, Ok(200));
    let Ok(Response::Integrations(IntegrationsResponse::LinearSignedIn { account })) = signed
    else {
        panic!("{signed:?}");
    };
    warm_up_synced(shared, account.id, since).await;
    account.id
}

/// Waits until the warm-up that the sign-in of `account` started after `since`
/// has finished its sync of the Unstarted scope. One still running would read
/// the fake's issues after the test has changed them, or answer the test's own
/// sync with what it read before. [`sync::fresh`] is no sign of that: it says
/// yes once the sync is stored, before the sync hands its result out. Panics
/// after [`crate::PATIENCE`].
async fn warm_up_synced(shared: &Arc<Shared>, account: LinearAccountId, since: Instant) {
    let key = (account, IssueScope::Unstarted);
    let linear = &shared.integrations.linear;
    let finished = async {
        loop {
            let synced = crate::state::lock(&linear.synced)
                .get(&key)
                .copied()
                .flatten();
            if synced.is_some_and(|at| at >= since)
                && !crate::state::lock(&linear.syncs).contains_key(&key)
            {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
    };
    tokio::time::timeout(crate::PATIENCE, finished)
        .await
        .expect("the warm-up never synced");
}

/// Follows the Integrations feed as an app would.
pub(crate) fn follow(shared: &Arc<Shared>) -> mpsc::Receiver<ServerFrame> {
    let (frames, received) = mpsc::channel(64);
    let outbox = Outbox::new(ConnectionId(7), frames);
    super::super::feed::subscribe(shared, Subscriber::new(RequestId(3), outbox));
    received
}

/// Drains subscription `received`, returning only its integration notices.
pub(crate) fn notices(received: &mut mpsc::Receiver<ServerFrame>) -> Vec<IntegrationsNotice> {
    let mut found = Vec::new();
    while let Ok(frame) = received.try_recv() {
        if let ServerFrame::Update {
            update: Update::Integrations(IntegrationsUpdate::Notice { notice, .. }),
            ..
        } = frame
        {
            found.push(notice);
        }
    }
    found
}

#[tokio::test(flavor = "multi_thread")]
async fn a_sign_in_keeps_both_tokens_in_the_keyring() {
    let (fake, fixture) = world().await;
    let shared = &fixture.shared;
    let account = sign_in(shared, &fake, "org-a").await;
    let pair = tokens::pair(&shared.integrations.keyring, account)
        .await
        .unwrap();
    for token in [pair.access, pair.refresh] {
        assert!(token.unwrap().expose().starts_with("lin_oauth_"));
    }
    let again = sign_in(shared, &fake, "org-a").await;
    assert_eq!(again, account, "one account per organization");
    assert_eq!(accounts(shared).len(), 1);
}

/// An account from before its tokens shared an entry works as it is, and its
/// next refresh moves them there.
#[tokio::test(flavor = "multi_thread")]
async fn tokens_kept_apart_still_work_and_move_together_at_the_next_refresh() {
    let (fake, fixture) = world().await;
    let shared = &fixture.shared;
    let account = sign_in(shared, &fake, "org-a").await;
    let keyring = &shared.integrations.keyring;
    let pair = tokens::pair(keyring, account).await.unwrap();
    let apart = keys::linear_apart(account);
    for (key, token) in apart.iter().zip([&pair.access, &pair.refresh]) {
        let token = token.as_ref().unwrap().expose().to_owned();
        keyring.set(key, "Linear", &token.into()).await.unwrap();
    }
    keyring.delete(&keys::linear_tokens(account)).await.unwrap();

    let used = tokens::access(shared, account).await.unwrap();
    assert_eq!(Some(&used), pair.access.as_ref());
    accounts::set_expiry(shared, account, 0).unwrap();
    let refreshed = tokens::access(shared, account).await.unwrap();

    assert_ne!(refreshed, used);
    for key in &apart {
        assert!(keyring.get(key).await.unwrap().is_none());
    }
    let moved = tokens::pair(keyring, account).await.unwrap();
    assert_eq!(moved.access, Some(refreshed));
    assert_ne!(moved.refresh, pair.refresh);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_keyring_refusal_keeps_the_account_addressing_its_tokens() {
    let fake = FakeLinear::start().await.unwrap();
    let endpoints = fake.endpoints();
    let fixture = Fixture::with_config(|config| {
        config.integrations.linear = Some(endpoints);
    })
    .await;
    let shared = &fixture.shared;
    shared
        .integrations
        .keyring
        .replace_for_tests(Store::memory_failing(StoreError::NoKeyring));
    let account: LinearAccountId = "00000000-0000-0000-0000-000000000001".parse().unwrap();
    accounts::upsert(
        shared,
        &accounts::Row {
            id: account,
            organization: LinearOrganizationId::new("org-a"),
            organization_name: "Acme".to_owned(),
            url_key: "acme".to_owned(),
            viewer_id: "viewer-a".to_owned(),
            viewer_name: "Ada".to_owned(),
            access_expires_at: 0,
            reconnect: false,
            waiting: false,
            client_id: None,
        },
    )
    .unwrap();

    let answer = handle(shared, R::LinearSignOut { account }).await;

    assert_eq!(
        answer,
        Err(Failure::Integrations(
            IntegrationsFailure::KeyringUnavailable {
                keyring: KeyringProblem::NoKeyring,
            },
        ))
    );
    assert!(accounts::get(shared, account).is_some());
}

/// A detail read observes the state change in the Backlog.
#[tokio::test(flavor = "multi_thread")]
async fn a_detail_read_removes_a_started_issue_from_the_backlog() {
    let (fake, fixture) = world().await;
    let shared = &fixture.shared;
    let account = sign_in(shared, &fake, "org-a").await;
    sync::sync(shared, account, IssueScope::Unstarted)
        .await
        .unwrap();
    assert!(
        backlog(shared)
            .iter()
            .any(|issue| issue.identifier == "ENG-1")
    );

    fake.seed(org(
        "org-a",
        "Acme",
        "team-a",
        vec![issue("a-1", "ENG-1", "team-a", "started", 10)],
    ));
    super::reads::fetch_detail(shared, account, "a-1")
        .await
        .unwrap();

    assert!(
        backlog(shared)
            .iter()
            .all(|issue| issue.identifier != "ENG-1")
    );
}

/// A full sync prunes only unseen rows within the range it covered.
#[tokio::test(flavor = "multi_thread")]
async fn full_syncs_prune_only_within_the_covered_timestamps() {
    let (fake, fixture) = world().await;
    let shared = &fixture.shared;
    fake.seed(org(
        "org-a",
        "Acme",
        "team-a",
        vec![
            issue("old", "ENG-1", "team-a", "unstarted", 1),
            issue("middle", "ENG-2", "team-a", "unstarted", 15),
            issue("new", "ENG-3", "team-a", "unstarted", 27),
        ],
    ));
    let account = sign_in(shared, &fake, "org-a").await;
    sync::sync(shared, account, IssueScope::Unstarted)
        .await
        .unwrap();
    let held = || {
        backlog(shared)
            .into_iter()
            .map(|issue| issue.identifier)
            .collect::<Vec<_>>()
    };

    let many = (10..610)
        .map(|n| {
            issue(
                &format!("a-{n}"),
                &format!("ENG-{n}"),
                "team-a",
                "unstarted",
                if n < 310 { 10 } else { 25 },
            )
        })
        .collect();
    fake.seed(org("org-a", "Acme", "team-a", many));
    sync::sync(shared, account, IssueScope::Unstarted)
        .await
        .unwrap();
    let capped = held();
    assert!(capped.contains(&"ENG-1".to_owned()));
    assert!(!capped.contains(&"ENG-2".to_owned()));
    assert!(!capped.contains(&"ENG-3".to_owned()));
    assert_eq!(capped.len(), 501);
    fake.seed(org(
        "org-a",
        "Acme",
        "team-a",
        vec![issue("new", "ENG-3", "team-a", "unstarted", 27)],
    ));
    super::reads::fetch_detail(shared, account, "new")
        .await
        .unwrap();

    fake.seed(org(
        "org-a",
        "Acme",
        "team-a",
        vec![issue("a-1", "ENG-4", "team-a", "unstarted", 25)],
    ));
    sync::sync(shared, account, IssueScope::Unstarted)
        .await
        .unwrap();
    assert_eq!(held(), ["ENG-4"]);
    fake.seed(org("org-a", "Acme", "team-a", Vec::new()));
    sync::sync(shared, account, IssueScope::Unstarted)
        .await
        .unwrap();
    assert_eq!(held(), [] as [String; 0]);
}

/// An older Window page adds membership while preserving the newer issue fields.
#[tokio::test(flavor = "multi_thread")]
async fn an_old_sync_page_adds_window_membership_without_overwriting_the_newer_issue() {
    let (fake, fixture) = world().await;
    let shared = &fixture.shared;
    let account = sign_in(shared, &fake, "org-a").await;
    sync::sync(shared, account, IssueScope::Unstarted)
        .await
        .unwrap();
    let renamed = issue("a-1", "ENG-1", "team-a", "started", 20);
    fake.seed(org("org-a", "Acme", "team-a", vec![renamed]));
    super::reads::write(
        shared,
        account,
        "a-1",
        json!({"title": "Renamed in Linear"}),
    )
    .await
    .unwrap();
    fake.seed(org(
        "org-a",
        "Acme",
        "team-a",
        vec![issue("a-1", "ENG-1", "team-a", "unstarted", 1)],
    ));
    sync::sync(shared, account, IssueScope::Window)
        .await
        .unwrap();

    let row = accounts::get(shared, account).unwrap();
    let listed = super::cache::rows(
        shared,
        &[row],
        crate::integrations::local::SCOPE_WINDOW,
        None,
    );
    assert_eq!(
        listed
            .iter()
            .find(|row| row.identifier == "ENG-1")
            .unwrap()
            .title,
        "Renamed in Linear"
    );
    assert!(backlog(shared).iter().all(|row| row.identifier != "ENG-1"));
}

/// An older page cannot put an issue back in a state list its newer state left.
#[tokio::test(flavor = "multi_thread")]
async fn an_old_sync_page_cannot_restore_the_state_membership_a_newer_read_cleared() {
    use crate::integrations::local::{SCOPE_STARTED, SCOPE_WINDOW};
    let (fake, fixture) = world().await;
    let shared = &fixture.shared;
    let account = sign_in(shared, &fake, "org-a").await;
    let seeded = |state: &str, updated: u32| {
        org(
            "org-a",
            "Acme",
            "team-a",
            vec![issue("a-1", "ENG-1", "team-a", state, updated)],
        )
    };
    fake.seed(seeded("canceled", 20));
    sync::sync(shared, account, IssueScope::Window)
        .await
        .unwrap();
    fake.seed(seeded("started", 1));
    sync::sync(shared, account, IssueScope::Started)
        .await
        .unwrap();

    let listed = |bit| {
        let row = accounts::get(shared, account).unwrap();
        super::cache::rows(shared, &[row], bit, None)
            .iter()
            .any(|row| row.identifier == "ENG-1")
    };
    assert!(!listed(SCOPE_STARTED), "its newer state is canceled");
    assert!(listed(SCOPE_WINDOW));
}

/// A detail read persists its row fields without writing the unused JSON.
#[tokio::test(flavor = "multi_thread")]
async fn fetching_details_does_not_store_the_full_payload() {
    let (fake, fixture) = world().await;
    let shared = &fixture.shared;
    let account = sign_in(shared, &fake, "org-a").await;
    fake.describe("a-1", "full detail");
    let found = super::reads::fetch_detail(shared, account, "a-1")
        .await
        .unwrap();
    assert_eq!(found.description.as_deref(), Some("full detail"));
    let cached = shared
        .state
        .store()
        .read(|sql| {
            Ok(sql.query_row(
                "SELECT detail_json, detail_fetched_at FROM linear_issues WHERE id = 'a-1'",
                [],
                |row| {
                    Ok((
                        row.get::<_, Option<String>>(0)?,
                        row.get::<_, Option<i64>>(1)?,
                    ))
                },
            )?)
        })
        .unwrap();
    assert_eq!(cached, (None, None));
}

/// A live lookup can resolve an identifier whose other cached match is gone.
#[tokio::test(flavor = "multi_thread")]
async fn cached_duplicates_do_not_refuse_a_unique_live_issue() {
    let (fake, fixture) = world().await;
    let shared = &fixture.shared;
    let acme = sign_in(shared, &fake, "org-a").await;
    let bolt = sign_in(shared, &fake, "org-b").await;
    sync::sync(shared, acme, IssueScope::Unstarted)
        .await
        .unwrap();
    sync::sync(shared, bolt, IssueScope::Unstarted)
        .await
        .unwrap();
    fake.seed(org("org-b", "Bolt", "team-b", Vec::new()));
    assert!(super::reads::resolve(shared, None, "ENG-1").await.is_ok());
}

/// The agent's Window list excludes cache entries obtained only through search.
#[tokio::test(flavor = "multi_thread")]
async fn the_agent_window_excludes_search_only_rows() {
    let (fake, fixture) = world().await;
    let shared = &fixture.shared;
    let account = sign_in(shared, &fake, "org-a").await;
    sync::sync(shared, account, IssueScope::Window)
        .await
        .unwrap();
    fake.seed(org(
        "org-a",
        "Acme",
        "team-a",
        vec![issue("only-search", "ENG-42", "team-a", "started", 5)],
    ));
    super::reads::search(shared, "ENG-42", Some(account), None, false)
        .await
        .unwrap();

    let listed = super::port::list(shared, &account.to_string(), None, None, false)
        .await
        .unwrap();
    assert!(listed.iter().any(|issue| issue.identifier == "ENG-1"));
    assert!(listed.iter().all(|issue| issue.identifier != "ENG-42"));
}

/// A cache the agent's list can't read is a refusal, not an empty list.
#[tokio::test(flavor = "multi_thread")]
async fn an_unreadable_cache_refuses_the_agents_list() {
    let (fake, fixture) = world().await;
    let shared = &fixture.shared;
    let account = sign_in(shared, &fake, "org-a").await;
    sync::sync(shared, account, IssueScope::Window)
        .await
        .unwrap();
    shared
        .state
        .store()
        .local(|sql| {
            sql.execute(
                "ALTER TABLE linear_issues RENAME COLUMN branch_name TO gone",
                [],
            )?;
            Ok(())
        })
        .unwrap();

    let listed = super::port::list(shared, &account.to_string(), None, None, false).await;

    assert!(listed.is_err(), "{listed:?}");
}

/// A replacement viewer starts with only the cached rows and tables they can read.
#[tokio::test(flavor = "multi_thread")]
async fn replacing_a_viewer_forgets_the_previous_viewers_cache() {
    let (fake, fixture) = world().await;
    let shared = &fixture.shared;
    let account = sign_in(shared, &fake, "org-a").await;
    sync::sync(shared, account, IssueScope::Window)
        .await
        .unwrap();
    let mut replacement = org("org-a", "Acme", "team-a", Vec::new());
    replacement.viewer = ("new-viewer".to_owned(), "New viewer".to_owned());
    fake.seed(replacement);
    assert_eq!(sign_in(shared, &fake, "org-a").await, account);

    assert_eq!(backlog(shared), [] as [TrackerIssue; 0]);
    assert_eq!(
        super::cache::found(shared, account, None).unwrap(),
        [] as [ensemblr_linear::model::Issue; 0]
    );
    assert!(!sync::fresh(shared, account, IssueScope::Window));
    assert_ne!(
        super::cache::metadata(shared, account).map(|(tables, _)| tables.viewer.id),
        Some("org-a-viewer".to_owned())
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_synced_issue_lists_with_its_states_own_name() {
    let (fake, fixture) = world().await;
    let shared = &fixture.shared;
    let account = sign_in(shared, &fake, "org-a").await;
    fake.seed(org(
        "org-a",
        "Acme",
        "team-a",
        vec![issue("a-7", "ENG-7", "team-a", "started", 3)],
    ));
    sync::sync(shared, account, IssueScope::Started)
        .await
        .unwrap();

    let row = accounts::get(shared, account).unwrap();
    let listed = super::cache::rows(
        shared,
        &[row],
        crate::integrations::local::SCOPE_STARTED,
        None,
    );
    let named: Vec<_> = listed
        .iter()
        .map(|issue| (issue.identifier.as_str(), issue.state_name.as_str()))
        .collect();
    assert!(named.contains(&("ENG-7", "In Progress")), "{named:?}");
}

/// A cached row and a live search hit both name the user their account signed
/// in as.
#[tokio::test(flavor = "multi_thread")]
async fn a_linear_row_names_its_accounts_viewer() {
    let (fake, fixture) = world().await;
    let shared = &fixture.shared;
    let account = sign_in(shared, &fake, "org-a").await;
    sync::sync(shared, account, IssueScope::Unstarted)
        .await
        .unwrap();

    let viewers = |rows: &[TrackerIssue]| {
        rows.iter()
            .map(|row| row.viewer.clone())
            .collect::<HashSet<_>>()
    };
    let signed_in = HashSet::from([Some("org-a-viewer".to_owned())]);
    assert_eq!(viewers(&backlog(shared)), signed_in);

    let Ok(Response::Integrations(IntegrationsResponse::Issues { issues, .. })) = handle(
        shared,
        R::SearchIssues {
            term: "ENG".to_owned(),
            account: None,
            team: None,
            started: false,
        },
    )
    .await
    else {
        panic!("expected search hits");
    };
    assert_eq!(viewers(&issues), signed_in);
}

/// Runs the Workspace op `op` with `arguments` for `origin`; its reply,
/// which must not be a refusal envelope.
async fn run(shared: &Arc<Shared>, origin: &Origin, op: Op, arguments: Value) -> Value {
    crate::control::ops::workspace::tests::run(shared, origin, op, arguments)
        .await
        .unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn phase_12s_rules_hold_over_the_real_backend() {
    let (fake, fixture) = world().await;
    let shared = &fixture.shared;
    let acme = sign_in(shared, &fake, "org-a").await;
    let bolt = sign_in(shared, &fake, "org-b").await;
    let origin = fixture.root(SessionModes::OFF);
    let new = json!({"teamId": "team-a", "title": "A new thing", "stateId": "team-a-backlog"});

    let first = run(shared, &origin, Op::LinearCreateIssue, new.clone()).await;
    assert_eq!(first["status"], "refused", "{first}");

    let ambiguous = run(
        shared,
        &origin,
        Op::LinearGetIssue,
        json!({"issueId": "ENG-1"}),
    )
    .await;
    assert_eq!(ambiguous["status"], "refused");
    assert_eq!(
        ambiguous["accounts"],
        json!([acme.to_string(), bolt.to_string()])
    );

    let listed = run(shared, &origin, Op::LinearListIssues, json!({})).await;
    assert_eq!(listed["status"], "ok", "{listed}");
    assert_eq!(listed["issues"].as_array().unwrap().len(), 3);
    run(shared, &origin, Op::LinearGetMetadata, json!({})).await;

    let named = acme.to_string();
    let done = json!({"issueId": "ENG-1", "accountId": named, "stateId": "team-a-done"});
    let refused = run(shared, &origin, Op::LinearUpdateIssue, done).await;
    assert_eq!(refused["status"], "refused", "{refused}");
    let mutated = |fake: &FakeLinear| {
        fake.requests()
            .iter()
            .filter(|request| {
                matches!(
                    request.operation.as_deref(),
                    Some("IssueUpdate" | "IssueCreate")
                )
            })
            .count()
    };
    assert_eq!(mutated(&fake), 0, "nothing in a refused call is applied");

    let review = json!({"issueId": "ENG-1", "accountId": named, "stateId": "team-a-in-review"});
    let moved = run(shared, &origin, Op::LinearUpdateIssue, review).await;
    assert_eq!(moved["status"], "ok", "{moved}");
    assert_eq!(fake.state_of("a-1").as_deref(), Some("started"));

    let filed = run(shared, &origin, Op::LinearCreateIssue, new).await;
    assert_eq!(filed["status"], "ok", "{filed}");
    assert_eq!(mutated(&fake), 2);
    for request in fake.requests() {
        if request.operation.as_deref() == Some("IssueCreate") {
            assert_eq!(request.organization.as_deref(), Some("org-a"));
        }
    }
}

fn linked(organization: &str, issue: &str, identifier: &str, team: &str) -> LinkedIssue {
    LinkedIssue {
        url: format!("https://linear.app/x/issue/{identifier}"),
        tracker: Tracker::Linear(Box::new(LinearIssueRef {
            organization: LinearOrganizationId::new(organization),
            issue: LinearIssueId::new(issue),
            identifier: identifier.to_owned(),
            team: LinearTeamId::new(team),
        })),
    }
}

#[tokio::test]
async fn a_close_out_that_cant_read_the_accounts_fails_and_reports_no_missing_account() {
    let (fake, fixture) = world().await;
    let shared = &fixture.shared;
    sign_in(shared, &fake, "org-a").await;
    shared
        .state
        .store()
        .local(|sql| {
            Ok(sql.execute_batch("ALTER TABLE linear_accounts RENAME COLUMN url_key TO gone")?)
        })
        .unwrap();
    let mut feed = follow(shared);
    let issue = linked("org-a", "a-1", "ENG-1", "team-a");

    assert_eq!(complete(shared, &issue).await, Ok(IssueCloseOut::Failed));
    assert!(
        !notices(&mut feed)
            .iter()
            .any(|notice| matches!(notice, IntegrationsNotice::LinearCloseOutSkipped { .. }))
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn the_close_out_completes_leaves_done_and_skips_unavailable_organizations() {
    let (fake, fixture) = world().await;
    let shared = &fixture.shared;
    sign_in(shared, &fake, "org-a").await;
    let mut feed = follow(shared);
    let issue = linked("org-a", "a-1", "ENG-1", "team-a");

    assert_eq!(complete(shared, &issue).await, Ok(IssueCloseOut::Closed));
    assert_eq!(fake.state_of("a-1").as_deref(), Some("completed"));
    let updates: Vec<Value> = fake
        .requests()
        .into_iter()
        .filter(|request| request.operation.as_deref() == Some("IssueUpdate"))
        .map(|request| request.variables)
        .collect();
    assert_eq!(updates.len(), 1);
    assert_eq!(updates[0]["input"]["stateId"], "team-a-done");

    assert_eq!(
        complete(shared, &issue).await,
        Ok(IssueCloseOut::AlreadyDone)
    );
    let mutations = fake
        .requests()
        .iter()
        .filter(|request| request.operation.as_deref() == Some("IssueUpdate"))
        .count();
    assert_eq!(mutations, 1, "a done issue is left alone");

    let missing = linked("org-a", "gone", "ENG-9", "team-a");
    assert_eq!(
        complete(shared, &missing).await,
        Ok(IssueCloseOut::Failed),
        "a close that failed with its account connected is a real failure"
    );

    let elsewhere = linked("org-b", "b-1", "ENG-1", "team-b");
    assert_eq!(
        complete(shared, &elsewhere).await,
        Err(UnconnectedTracker::Linear)
    );
    assert!(
        notices(&mut feed).contains(&IntegrationsNotice::LinearCloseOutSkipped {
            organization: LinearOrganizationId::new("org-b"),
        })
    );

    let bolt = sign_in(shared, &fake, "org-b").await;
    tokens::reconnect(shared, bolt);
    assert_eq!(
        complete(shared, &elsewhere).await,
        Err(UnconnectedTracker::Linear),
        "one to connect again counts as not connected"
    );
    assert!(
        notices(&mut feed).contains(&IntegrationsNotice::LinearCloseOutSkipped {
            organization: LinearOrganizationId::new("org-b"),
        })
    );
}

/// Returns native MCP brief facts for `role` and `plan` without a linked policy override.
pub(crate) fn facts(role: Role, plan: bool) -> BriefFacts<'static> {
    BriefFacts {
        modes: SessionModes {
            plan,
            ..SessionModes::OFF
        },
        role,
        spelling: Spelling::Mcp,
        mechanism: Mechanism::Native,
        plan: None,
        approved: None,
        linked: &[],
        restored: None,
        worktree: WorktreeBrief::default(),
        forge: None,
        fork: ensemblr_policy::brief::ForkBrief::default(),
        continued: None,
        mismatch: None,
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_linear_workspace_gets_the_directive_by_role_and_its_linked_issue() {
    let (fake, fixture) = world().await;
    let shared = &fixture.shared;
    let account = sign_in(shared, &fake, "org-a").await;
    sync::sync(shared, account, IssueScope::Unstarted)
        .await
        .unwrap();
    let origin = fixture.root(SessionModes::OFF);
    let session = origin.session().unwrap();
    assert_eq!(
        directive(shared, session, &facts(Role::Root, false), None),
        None
    );

    let set = |tracker: Tracker| {
        let mut records = shared.state.records_mut();
        let entry = records.workspaces.get_mut(&fixture.workspace).unwrap();
        entry.workspace.source = Source::Issue {
            title: "Work on ENG-1".to_owned(),
            url: "https://linear.app/acme/issue/ENG-1".to_owned(),
            tracker,
        };
    };
    let LinkedIssue { tracker, .. } = linked("org-a", "a-1", "ENG-1", "team-a");
    set(tracker);
    let root = directive(
        shared,
        session,
        &facts(Role::Root, false),
        Some("before".to_owned()),
    )
    .unwrap();
    assert!(root.starts_with("before\n\n"), "{root}");
    assert!(root.contains("ENG-1") && root.contains("Acme") && root.contains("unstarted"));
    assert!(
        root.contains("mcp__ensemblr__ensemblr_linear_update_issue"),
        "{root}"
    );
    let planning = directive(shared, session, &facts(Role::Root, true), None).unwrap();
    assert!(planning.contains("plan"));
    let sub_agent = directive(shared, session, &facts(Role::Leaf, false), None).unwrap();
    assert!(sub_agent.contains("report") && !sub_agent.contains("In Review"));

    let linked_issue = run(shared, &origin, Op::GetLinkedIssue, json!({})).await;
    assert_eq!(
        linked_issue["issue"]["identifier"], "ENG-1",
        "{linked_issue}"
    );
    assert_eq!(linked_issue["issue"]["accountId"], account.to_string());

    set(Tracker::Github {
        number: 4,
        id: None,
    });
    assert_eq!(
        directive(shared, session, &facts(Role::Root, false), None),
        None
    );
}

/// Verifies the registry keeps Linear's unnamed and explicit reconnect failure codes distinct.
#[tokio::test]
async fn unnamed_linear_lookup_preserves_not_connected() {
    use super::accounts::{self as linear_accounts, Row};
    use crate::integrations::tracker::{ReadDepth, TrackerAccounts as _, TrackerRegistry};
    let fixture = Fixture::with_config(|_| {}).await;
    let shared = &fixture.shared;
    let id = LinearAccountId::from_uuid(uuid::Uuid::now_v7());
    linear_accounts::upsert(
        shared,
        &Row {
            id,
            organization: LinearOrganizationId::new("org"),
            organization_name: "Org".into(),
            url_key: "org".into(),
            viewer_id: "user".into(),
            viewer_name: "User".into(),
            access_expires_at: 0,
            reconnect: false,
            waiting: false,
            client_id: None,
        },
    )
    .unwrap();
    assert!(linear_accounts::require_reconnect(shared, id));
    assert_eq!(
        TrackerRegistry
            .issue(shared, None, "issue", ReadDepth::Detail)
            .await
            .unwrap_err(),
        Failure::Integrations(IntegrationsFailure::LinearNotConnected)
    );
    assert!(matches!(
        TrackerRegistry
            .issue(shared, Some(id.into()), "issue", ReadDepth::Detail)
            .await,
        Err(Failure::Integrations(
            IntegrationsFailure::LinearReconnectRequired { .. }
        ))
    ));
}
