//! Regressions for Linear refreshes, account replacement and wire notices.

use std::time::Duration;

use chrono::{DateTime, SecondsFormat, Utc};
use ensemblr_linear::fake::{Failure as FakeFailure, Issue, Recorded};
use ensemblr_protocol::{IntegrationsResponse, IssueScope, Response, TrackerFilter};
use serde_json::json;

use super::{R, accounts, backlog, follow, handle, issue, notices, org, run, sign_in, sync, world};
use crate::integrations::linear::{self, problem::Problem, reads};

/// A fresh scope picks up multiple pages and removes archived issues.
/// A second read inside the account's gap uses the cache.
#[tokio::test(flavor = "multi_thread")]
async fn a_fresh_board_uses_a_paged_delta_and_removes_archived_issues() {
    let (fake, fixture) = world().await;
    let shared = &fixture.shared;
    let account = sign_in(shared, &fake, "org-a").await;
    sync::sync(shared, account, IssueScope::Unstarted)
        .await
        .unwrap();
    let timestamp = Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true);
    let mut issues = (0..51)
        .map(|id| {
            let mut row = issue(
                &format!("new-{id}"),
                &format!("NEW-{id}"),
                "team-a",
                "unstarted",
                0,
            );
            row.updated_at.clone_from(&timestamp);
            row
        })
        .collect::<Vec<_>>();
    let mut archived = issue("a-1", "ENG-1", "team-a", "unstarted", 1);
    archived.updated_at = timestamp;
    issues.push(archived);
    fake.seed(org("org-a", "Acme", "team-a", issues));
    fake.archive("org-a", "a-1");

    tokio::join!(
        linear::refresh(shared, false),
        linear::refresh(shared, false)
    );

    let held = backlog(shared);
    assert!(held.iter().all(|row| row.identifier != "ENG-1"));
    assert_eq!(
        held.iter()
            .filter(|row| row.identifier.starts_with("NEW-"))
            .count(),
        51
    );
    assert_eq!(
        fake.requests()
            .iter()
            .filter(|request| request.operation.as_deref() == Some("IssuesDelta"))
            .count(),
        2
    );
}

/// A timestamp tie spanning five pages is caught up in two eligible reads.
#[tokio::test(flavor = "multi_thread")]
async fn a_large_delta_resumes_at_its_cursor_on_the_next_eligible_read() {
    let (fake, fixture) = world().await;
    let shared = &fixture.shared;
    let account = sign_in(shared, &fake, "org-a").await;
    sync::sync(shared, account, IssueScope::Unstarted)
        .await
        .unwrap();
    let start = fake.requests().len();
    fake.seed(org(
        "org-a",
        "Acme",
        "team-a",
        recent_issues(201, Utc::now()),
    ));

    linear::refresh(shared, false).await;
    assert_eq!(
        backlog(shared)
            .iter()
            .filter(|row| row.identifier.starts_with("NEW-"))
            .count(),
        200
    );
    sync::make_delta_due(shared, account).await;
    linear::refresh(shared, false).await;

    assert_eq!(
        backlog(shared)
            .iter()
            .filter(|row| row.identifier.starts_with("NEW-"))
            .count(),
        201
    );
    let requests = fake.requests();
    let fetched = &requests[start..];
    assert_eq!(fetched.len(), 5);
    assert!(
        fetched
            .iter()
            .all(|request| request.operation.as_deref() == Some("IssuesDelta"))
    );
    assert_eq!(fetched.last().unwrap().variables["after"], "200");
    assert_eq!(
        fetched.last().unwrap().variables["since"],
        fetched.first().unwrap().variables["since"]
    );
}

/// A rejected saved cursor restarts the next eligible delta at the watermark.
#[tokio::test(flavor = "multi_thread")]
async fn an_invalid_delta_cursor_restarts_from_the_watermark() {
    let (fake, fixture) = world().await;
    let shared = &fixture.shared;
    let account = sign_in(shared, &fake, "org-a").await;
    sync::sync(shared, account, IssueScope::Unstarted)
        .await
        .unwrap();
    let timestamp = Utc::now();
    fake.seed(org(
        "org-a",
        "Acme",
        "team-a",
        recent_issues(201, timestamp),
    ));
    linear::refresh(shared, false).await;

    fake.fail("org-a", FakeFailure::InvalidDeltaCursor);
    sync::make_delta_due(shared, account).await;
    linear::refresh(shared, false).await;
    let rejected = deltas(fake.requests());
    assert_eq!(rejected.len(), 5);
    assert_eq!(rejected.last().unwrap().variables["after"], "200");

    fake.heal("org-a");
    sync::make_delta_due(shared, account).await;
    linear::refresh(shared, false).await;
    let attempts = deltas(fake.requests());
    let restarted = &attempts[rejected.len()].variables;
    assert!(restarted["after"].is_null());
    let since = (timestamp - Duration::from_secs(60)).to_rfc3339_opts(SecondsFormat::Millis, true);
    assert_eq!(restarted["since"], since);
}

/// Any failed read of a saved cursor, not only an invalid one, restarts the
/// next eligible delta at the watermark.
#[tokio::test(flavor = "multi_thread")]
async fn a_failed_resumed_read_restarts_the_next_delta_at_the_watermark() {
    let (fake, fixture) = world().await;
    let shared = &fixture.shared;
    let account = sign_in(shared, &fake, "org-a").await;
    sync::sync(shared, account, IssueScope::Unstarted)
        .await
        .unwrap();
    let timestamp = Utc::now();
    fake.seed(org(
        "org-a",
        "Acme",
        "team-a",
        recent_issues(201, timestamp),
    ));
    linear::refresh(shared, false).await;

    fake.fail("org-a", FakeFailure::Http500);
    sync::make_delta_due(shared, account).await;
    linear::refresh(shared, false).await;
    let failed = deltas(fake.requests());
    assert_eq!(failed.last().unwrap().variables["after"], "200");

    fake.heal("org-a");
    sync::make_delta_due(shared, account).await;
    linear::refresh(shared, false).await;
    let attempts = deltas(fake.requests());
    let restarted = &attempts[failed.len()].variables;
    assert!(restarted["after"].is_null());
    let since = (timestamp - Duration::from_secs(60)).to_rfc3339_opts(SecondsFormat::Millis, true);
    assert_eq!(restarted["since"], since);
}

/// A successful full sync of the account drops an unfinished delta cursor.
#[tokio::test(flavor = "multi_thread")]
async fn a_full_sync_drops_an_unfinished_delta_cursor() {
    let (fake, fixture) = world().await;
    let shared = &fixture.shared;
    let account = sign_in(shared, &fake, "org-a").await;
    sync::sync(shared, account, IssueScope::Unstarted)
        .await
        .unwrap();
    let timestamp = Utc::now();
    fake.seed(org(
        "org-a",
        "Acme",
        "team-a",
        recent_issues(201, timestamp),
    ));
    linear::refresh(shared, false).await;
    let before = deltas(fake.requests()).len();

    sync::sync(shared, account, IssueScope::Unstarted)
        .await
        .unwrap();
    sync::make_delta_due(shared, account).await;
    linear::refresh(shared, false).await;
    let attempts = deltas(fake.requests());
    let restarted = &attempts[before].variables;
    assert!(restarted["after"].is_null());
    let since = (timestamp - Duration::from_secs(60)).to_rfc3339_opts(SecondsFormat::Millis, true);
    assert_eq!(restarted["since"], since);
}

/// A due full sync waits while a delta range is unfinished, so a bulk change
/// older than the cursor can't hide the archive that follows it.
#[tokio::test(flavor = "multi_thread")]
async fn a_due_full_sync_waits_for_an_unfinished_delta_range() {
    let (fake, fixture) = world().await;
    let shared = &fixture.shared;
    let account = sign_in(shared, &fake, "org-a").await;
    let now = Utc::now();
    let stamp = |at: DateTime<Utc>| at.to_rfc3339_opts(SecondsFormat::Millis, true);
    let mut cached = issue("a-1", "ENG-1", "team-a", "unstarted", 1);
    cached.updated_at = stamp(now - Duration::from_mins(2));
    fake.seed(org("org-a", "Acme", "team-a", vec![cached.clone()]));
    sync::sync(shared, account, IssueScope::Unstarted)
        .await
        .unwrap();
    let mut issues = recent_issues(201, now - Duration::from_mins(1));
    cached.updated_at = stamp(now);
    issues.push(cached);
    fake.seed(org("org-a", "Acme", "team-a", issues));
    fake.archive("org-a", "a-1");
    linear::refresh(shared, false).await;
    assert!(backlog(shared).iter().any(|row| row.identifier == "ENG-1"));

    sync::expire(shared, account);
    sync::make_delta_due(shared, account).await;
    let start = fake.requests().len();
    linear::refresh(shared, false).await;

    let resumed = deltas(fake.requests()[start..].to_vec());
    assert!(!resumed.first().unwrap().variables["after"].is_null());
    assert!(backlog(shared).iter().all(|row| row.identifier != "ENG-1"));
}

/// A delta that follows a long idle spell starts at the watermark, so an
/// archive older than any floor still reaches a row a capped sync kept.
#[tokio::test(flavor = "multi_thread")]
async fn a_delta_after_a_long_idle_spell_starts_at_the_watermark() {
    let (fake, fixture) = world().await;
    let shared = &fixture.shared;
    let account = sign_in(shared, &fake, "org-a").await;
    let now = Utc::now();
    let mut row = issue("a-1", "ENG-1", "team-a", "unstarted", 1);
    row.updated_at = (now - Duration::from_mins(30)).to_rfc3339_opts(SecondsFormat::Millis, true);
    fake.seed(org("org-a", "Acme", "team-a", vec![row.clone()]));
    sync::sync(shared, account, IssueScope::Unstarted)
        .await
        .unwrap();
    assert_eq!(backlog(shared).len(), 1);
    let watermark = now - Duration::from_mins(30);
    sync::set_watermark(shared, account, watermark).await;

    row.updated_at = (now - Duration::from_mins(20)).to_rfc3339_opts(SecondsFormat::Millis, true);
    fake.seed(org("org-a", "Acme", "team-a", vec![row]));
    fake.archive("org-a", "a-1");
    linear::refresh(shared, false).await;

    let sent = deltas(fake.requests());
    let since = (watermark - Duration::from_secs(60)).to_rfc3339_opts(SecondsFormat::Millis, true);
    assert_eq!(sent[0].variables["since"], since);
    assert_eq!(
        backlog(shared),
        [] as [ensemblr_core::integrations::TrackerIssue; 0]
    );
}

/// A failed page with partial data discards the whole attempt and keeps its since value.
#[tokio::test(flavor = "multi_thread")]
async fn a_graphql_error_on_delta_page_two_preserves_the_cache_and_watermark() {
    let (fake, fixture) = world().await;
    let shared = &fixture.shared;
    let account = sign_in(shared, &fake, "org-a").await;
    let initial = Utc::now() - Duration::from_secs(120);
    fake.seed(org("org-a", "Acme", "team-a", recent_issues(1, initial)));
    sync::sync(shared, account, IssueScope::Unstarted)
        .await
        .unwrap();
    linear::refresh(shared, false).await;
    let before = backlog(shared);

    fake.seed(org(
        "org-a",
        "Acme",
        "team-a",
        recent_issues(51, Utc::now()),
    ));
    fake.fail("org-a", FakeFailure::PartialDeltaAfterFirstPage);
    sync::make_delta_due(shared, account).await;
    linear::refresh(shared, false).await;
    assert_eq!(backlog(shared), before);

    let failed = deltas(fake.requests());
    assert_eq!(failed.len(), 3);
    assert_eq!(failed.last().unwrap().variables["after"], "50");
    fake.heal("org-a");
    sync::make_delta_due(shared, account).await;
    linear::refresh(shared, false).await;
    let attempts = deltas(fake.requests());
    assert_eq!(attempts.len(), 5);
    assert_eq!(attempts[3].variables, failed[1].variables);
    assert_eq!(backlog(shared).len(), 51);
}

/// A first delta uses a seven-minute floor; later ones overlap the last
/// update with no floor and avoid another request inside the 30-second gap.
#[tokio::test(flavor = "multi_thread")]
async fn delta_since_is_bounded_and_advances_with_overlap_after_the_gap() {
    let (fake, fixture) = world().await;
    let shared = &fixture.shared;
    let account = sign_in(shared, &fake, "org-a").await;
    let now = Utc::now();
    fake.seed(org(
        "org-a",
        "Acme",
        "team-a",
        recent_issues(1, now - Duration::from_secs(410)),
    ));
    sync::sync(shared, account, IssueScope::Unstarted)
        .await
        .unwrap();

    let lower = Utc::now() - Duration::from_secs(420);
    linear::refresh(shared, false).await;
    linear::refresh(shared, false).await;
    let first = deltas(fake.requests());
    assert_eq!(first.len(), 1);
    let first_since = delta_since(&first[0]);
    assert!(first_since >= lower - Duration::from_millis(1));
    assert!(first_since <= Utc::now() - Duration::from_secs(420));

    let latest = now - Duration::from_secs(120);
    fake.seed(org("org-a", "Acme", "team-a", recent_issues(1, latest)));
    sync::make_delta_due(shared, account).await;
    linear::refresh(shared, false).await;
    let second = &deltas(fake.requests())[1];
    let overlapped = (now - Duration::from_secs(470)).to_rfc3339_opts(SecondsFormat::Millis, true);
    assert_eq!(second.variables["since"], overlapped);
    assert!(
        delta_since(second) < first_since,
        "a watermark has no floor"
    );

    sync::make_delta_due(shared, account).await;
    linear::refresh(shared, false).await;
    let requests = deltas(fake.requests());
    assert_eq!(requests.len(), 3);
    let overlap = (latest - Duration::from_secs(60)).to_rfc3339_opts(SecondsFormat::Millis, true);
    assert_eq!(requests[2].variables["since"], overlap);
}

/// Returns `count` unstarted issues sharing the given Linear update timestamp.
fn recent_issues(count: usize, timestamp: DateTime<Utc>) -> Vec<Issue> {
    let timestamp = timestamp.to_rfc3339_opts(SecondsFormat::Millis, true);
    (0..count)
        .map(|id| {
            let mut row = issue(
                &format!("new-{id}"),
                &format!("NEW-{id}"),
                "team-a",
                "unstarted",
                0,
            );
            row.updated_at.clone_from(&timestamp);
            row
        })
        .collect()
}

/// Returns the delta calls from the fake's recorded `requests`.
fn deltas(requests: Vec<Recorded>) -> Vec<Recorded> {
    requests
        .into_iter()
        .filter(|request| request.operation.as_deref() == Some("IssuesDelta"))
        .collect()
}

/// Returns the timestamp sent as `since` in a recorded delta request.
fn delta_since(request: &Recorded) -> DateTime<Utc> {
    request.variables["since"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap()
}

/// The exhausted request bucket governs local refusals after a failed delta,
/// even when the complexity bucket resets later.
#[tokio::test(flavor = "multi_thread")]
async fn a_failed_delta_uses_the_exhausted_buckets_reset_for_local_refusals() {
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
    let reset_at_ms = linear::now_ms() + 60_000;
    fake.fail("org-a", FakeFailure::RateLimited { reset_at_ms });
    let before = backlog(shared);
    let mut feed = follow(shared);

    assert_eq!(
        sync::each(shared, &[acme], IssueScope::Unstarted, false).await,
        [(acme, Ok(sync::ReadSource::Cache))]
    );
    assert_eq!(backlog(shared), before);
    assert_eq!(
        notices(&mut feed),
        [] as [ensemblr_protocol::IntegrationsNotice; 0]
    );
    assert!(
        linear::freshness(shared)
            .iter()
            .all(|source| source.failure.is_none())
    );

    fake.heal("org-a");
    let requests = fake.requests().len();
    assert_eq!(
        reads::lookup(shared, acme, "a-1").await,
        Err(Problem::RateLimited {
            reset_at_ms: Some(reset_at_ms)
        })
    );
    assert_eq!(fake.requests().len(), requests);
    assert!(reads::lookup(shared, bolt, "b-1").await.is_ok());
}

/// The agent's comment resolves a busy issue without loading its detail.
#[tokio::test(flavor = "multi_thread")]
async fn commenting_uses_a_light_issue_lookup() {
    let (fake, fixture) = world().await;
    let shared = &fixture.shared;
    let account = sign_in(shared, &fake, "org-a").await;
    sync::sync(shared, account, IssueScope::Unstarted)
        .await
        .unwrap();
    let mut feed = follow(shared);
    fake.comment_on("a-1", 600);
    let origin = fixture.root(super::SessionModes::OFF);
    let result = run(
        shared,
        &origin,
        super::Op::LinearCreateComment,
        json!({
            "issueId": "ENG-1", "commentBody": "Found the cause",
        }),
    )
    .await;

    assert_eq!(result["status"], "ok", "{result}");
    let written = tokio::time::timeout(crate::PATIENCE, async {
        while let Some(frame) = feed.recv().await {
            if let ensemblr_protocol::ServerFrame::Update {
                update:
                    ensemblr_protocol::Update::Integrations(
                        ensemblr_protocol::IntegrationsUpdate::LinearChanged { written },
                    ),
                ..
            } = frame
                && !written.is_empty()
            {
                return written;
            }
        }
        panic!("Integrations feed ended before the write");
    })
    .await
    .unwrap();
    assert_eq!(
        written,
        [ensemblr_core::integrations::LinearIssueId::new("a-1")]
    );
    let operations = fake.requests();
    assert!(
        operations
            .iter()
            .any(|request| request.operation.as_deref() == Some("IssueLookup"))
    );
    assert!(operations.iter().all(|request| !matches!(
        request.operation.as_deref(),
        Some("IssueDetail" | "IssueComments")
    )));
}

/// Re-sign-in waits to install credentials until in-flight account work ends.
#[tokio::test(flavor = "multi_thread")]
async fn credential_replacement_waits_for_an_in_flight_account_reader() {
    let (fake, fixture) = world().await;
    let shared = &fixture.shared;
    let account = sign_in(shared, &fake, "org-a").await;
    sync::sync(shared, account, IssueScope::Unstarted)
        .await
        .unwrap();
    let gate = accounts::credentials(shared, account);
    let held = gate.read().await;
    let mut replacement = org("org-a", "Acme", "team-a", Vec::new());
    replacement.viewer = ("new-viewer".to_owned(), "New viewer".to_owned());
    fake.seed(replacement);
    let signing = Box::pin(sign_in(shared, &fake, "org-a"));
    let check_wait = async {
        while gate.try_read().is_ok() {
            tokio::task::yield_now().await;
        }
        assert_eq!(
            accounts::get(shared, account).unwrap().viewer_id,
            "org-a-viewer"
        );
        drop(held);
    };
    let (installed, ()) =
        tokio::time::timeout(crate::PATIENCE, async { tokio::join!(signing, check_wait) })
            .await
            .unwrap();
    assert_eq!(installed, account);
    assert_eq!(
        accounts::get(shared, account).unwrap().viewer_id,
        "new-viewer"
    );
}

/// A forced metadata request bypasses the five-minute cache.
#[tokio::test(flavor = "multi_thread")]
async fn forced_metadata_reads_linear_while_an_ordinary_read_uses_the_cache() {
    let (fake, fixture) = world().await;
    let shared = &fixture.shared;
    let account = sign_in(shared, &fake, "org-a").await;
    reads::load_metadata(shared, account).await.unwrap();
    let get = |force| {
        handle(
            shared,
            R::IssueMetadata {
                account: Some(ensemblr_core::integrations::TrackerAccountRef::Linear(
                    account,
                )),
                force,
            },
        )
    };
    let before = get(false).await.unwrap();
    let mut edited = org("org-a", "Acme", "team-a", Vec::new());
    edited.teams[0].name = "Platform".to_owned();
    fake.seed(edited);
    assert_eq!(get(false).await.unwrap(), before);
    assert_ne!(get(true).await.unwrap(), before);
}

/// A quiet read posts nothing and reading Bolt does not forget Acme’s failure.
#[tokio::test(flavor = "multi_thread")]
async fn a_successful_read_of_another_account_does_not_repeat_a_narrowed_notice() {
    let (fake, fixture) = world().await;
    let shared = &fixture.shared;
    let account = sign_in(shared, &fake, "org-a").await;
    sync::sync(shared, account, IssueScope::Unstarted)
        .await
        .unwrap();
    let other = sign_in(shared, &fake, "org-b").await;
    let mut feed = follow(shared);
    fake.fail("org-a", FakeFailure::Http500);
    let get = |account: ensemblr_core::integrations::LinearAccountId, quiet| {
        handle(
            shared,
            R::Issues {
                account: None,
                filter: TrackerFilter {
                    account: Some(account.into()),
                    ..TrackerFilter::default()
                },
                force: true,
                quiet,
            },
        )
    };

    get(account, true).await.unwrap();
    assert_eq!(
        notices(&mut feed),
        [] as [ensemblr_protocol::IntegrationsNotice; 0]
    );
    get(account, false).await.unwrap();
    get(other, false).await.unwrap();
    get(account, false).await.unwrap();
    assert_eq!(notices(&mut feed).len(), 1);
}

/// A failed or deferred delta keeps the narrowed notice deduplicated.
#[tokio::test(flavor = "multi_thread")]
async fn only_a_remote_read_clears_the_accounts_narrowed_notice() {
    let (fake, fixture) = world().await;
    let shared = &fixture.shared;
    let account = sign_in(shared, &fake, "org-a").await;
    sync::sync(shared, account, IssueScope::Unstarted)
        .await
        .unwrap();
    let mut feed = follow(shared);
    let get = |force| {
        handle(
            shared,
            R::Issues {
                account: None,
                filter: TrackerFilter {
                    account: Some(account.into()),
                    scope: IssueScope::Unstarted,
                    ..TrackerFilter::default()
                },
                force,
                quiet: false,
            },
        )
    };

    fake.fail("org-a", FakeFailure::Http500);
    get(true).await.unwrap();
    assert_eq!(notices(&mut feed).len(), 1);
    get(false).await.unwrap();
    get(false).await.unwrap();
    get(true).await.unwrap();
    assert_eq!(
        notices(&mut feed),
        [] as [ensemblr_protocol::IntegrationsNotice; 0]
    );

    fake.heal("org-a");
    sync::make_delta_due(shared, account).await;
    get(false).await.unwrap();
    fake.fail("org-a", FakeFailure::Http500);
    get(true).await.unwrap();
    assert_eq!(notices(&mut feed).len(), 1);
}

/// A named account or the only connected account goes straight to detail.
#[tokio::test(flavor = "multi_thread")]
async fn an_issue_in_one_account_needs_only_one_detail_request() {
    let (fake, fixture) = world().await;
    let shared = &fixture.shared;
    let account = sign_in(shared, &fake, "org-a").await;
    let origin = fixture.root(super::SessionModes::OFF);
    for named in [None, Some(account)] {
        let start = fake.requests().len();
        let reply = run(
            shared,
            &origin,
            super::Op::LinearGetIssue,
            json!({"issueId": "ENG-1", "accountId": named}),
        )
        .await;
        assert_eq!(reply["status"], "ok", "{reply}");
        let requests = fake.requests();
        let lookups: Vec<_> = requests[start..]
            .iter()
            .filter_map(|request| request.operation.as_deref())
            .filter(|operation| matches!(*operation, "IssueLookup" | "IssueDetail"))
            .collect();
        assert_eq!(lookups, ["IssueDetail"]);
    }
}

/// An archived issue remains outside Backlog after its detail is read live.
#[tokio::test(flavor = "multi_thread")]
async fn a_detail_read_cannot_restore_an_issue_removed_by_the_archive_delta() {
    let (fake, fixture) = world().await;
    let shared = &fixture.shared;
    let account = sign_in(shared, &fake, "org-a").await;
    let mut row = issue("a-1", "ENG-1", "team-a", "unstarted", 1);
    row.updated_at = Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true);
    fake.seed(org("org-a", "Acme", "team-a", vec![row]));
    sync::sync(shared, account, IssueScope::Unstarted)
        .await
        .unwrap();
    assert_eq!(backlog(shared).len(), 1);
    fake.archive("org-a", "a-1");

    linear::refresh(shared, false).await;
    assert_eq!(
        backlog(shared),
        [] as [ensemblr_core::integrations::TrackerIssue; 0]
    );
    assert!(
        handle(
            shared,
            R::Issue {
                account: Some(ensemblr_core::integrations::TrackerAccountRef::Linear(
                    account
                )),
                issue: "a-1".to_owned()
            }
        )
        .await
        .is_ok()
    );
    assert_eq!(
        backlog(shared),
        [] as [ensemblr_core::integrations::TrackerIssue; 0]
    );
}

/// Waits until a new account's background warm-up has sent its request for
/// the Unstarted scope, which is the second page read of a test that also
/// syncs the Window itself.
async fn warmed_up(fake: &ensemblr_linear::fake::FakeLinear) {
    let deadline = tokio::time::Instant::now() + crate::PATIENCE;
    while tokio::time::Instant::now() < deadline {
        let pages = fake
            .requests()
            .iter()
            .filter(|request| request.operation.as_deref() == Some("IssuesPage"))
            .count();
        if pages >= 2 {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

/// Push reads return cached rows without starting even a due refresh.
#[tokio::test(flavor = "multi_thread")]
async fn a_cached_list_read_sends_no_linear_requests_or_notices() {
    let (fake, fixture) = world().await;
    let shared = &fixture.shared;
    let account = sign_in(shared, &fake, "org-a").await;
    sync::sync(shared, account, IssueScope::Window)
        .await
        .unwrap();
    warmed_up(&fake).await;
    let start = fake.requests().len();
    let mut feed = follow(shared);
    fake.fail("org-a", FakeFailure::Http500);
    let read = |scope| {
        handle(
            shared,
            R::IssuesCached {
                account: None,
                filter: TrackerFilter {
                    account: Some(account.into()),
                    scope,
                    ..TrackerFilter::default()
                },
            },
        )
    };
    let Response::Integrations(IntegrationsResponse::Issues { issues, narrowed }) =
        read(IssueScope::Window).await.unwrap()
    else {
        panic!("expected cached issues");
    };
    assert_eq!(issues.len(), 2);
    assert_eq!(narrowed, [] as [ensemblr_protocol::AccountFailure; 0]);
    read(IssueScope::Started).await.unwrap();
    assert_eq!(fake.requests().len(), start);
    assert_eq!(
        notices(&mut feed),
        [] as [ensemblr_protocol::IntegrationsNotice; 0]
    );
}

/// Window drops excluded older rows and applies its account cap before any team filter.
#[tokio::test(flavor = "multi_thread")]
async fn the_window_prunes_displaced_rows_and_limits_both_lists_before_the_team_filter() {
    use crate::integrations::linear::cache;
    let (fake, fixture) = world().await;
    let shared = &fixture.shared;
    let account = sign_in(shared, &fake, "org-a").await;
    let displaced = issue("displaced", "ENG-9", "team-a", "completed", 0);
    fake.seed(org("org-a", "Acme", "team-a", vec![displaced.clone()]));
    sync::sync(shared, account, IssueScope::Window)
        .await
        .unwrap();
    let now = Utc::now();
    let mut rows = recent_issues(249, now - Duration::from_secs(60));
    let mut older = issue("older", "ALT-1", "team-alt", "completed", 0);
    older.updated_at =
        (now - Duration::from_secs(120)).to_rfc3339_opts(SecondsFormat::Millis, true);
    rows.extend([older, displaced]);
    let mut organization = org("org-a", "Acme", "team-a", rows);
    organization.teams.push(ensemblr_linear::fake::Team {
        id: "team-alt".to_owned(),
        key: "ALT".to_owned(),
        name: "Other".to_owned(),
    });
    fake.seed(organization);
    sync::sync(shared, account, IssueScope::Window)
        .await
        .unwrap();

    let row = accounts::get(shared, account).unwrap();
    assert!(
        !cache::rows(shared, &[row], 0, None)
            .iter()
            .any(|issue| issue.identifier == "ENG-9")
    );
    assert_eq!(
        cache::found(shared, account, Some("team-alt"))
            .unwrap()
            .len(),
        1
    );

    let mut newest = issue("fresh", "ENG-10", "team-a", "unstarted", 0);
    newest.updated_at = now.to_rfc3339_opts(SecondsFormat::Millis, true);
    fake.seed(org("org-a", "Acme", "team-a", vec![newest]));
    sync::each(shared, &[account], IssueScope::Window, false).await;
    assert_eq!(cache::found(shared, account, None).unwrap().len(), 250);
    assert_eq!(
        cache::found(shared, account, Some("team-alt")).unwrap(),
        [] as [ensemblr_linear::model::Issue; 0]
    );
    let Response::Integrations(IntegrationsResponse::Issues { issues, .. }) = handle(
        shared,
        R::IssuesCached {
            account: None,
            filter: TrackerFilter {
                account: Some(account.into()),
                team: Some(ensemblr_core::integrations::LinearTeamId::new("team-alt").to_string()),
                scope: IssueScope::Window,
            },
        },
    )
    .await
    .unwrap() else {
        panic!("expected cached issues");
    };
    assert_eq!(issues, [] as [ensemblr_core::integrations::TrackerIssue; 0]);
}

/// Verifies a top-level account selector narrows cached reads; takes no input.
#[tokio::test(flavor = "multi_thread")]
async fn a_tracker_account_selector_narrows_the_wire_read() {
    let (fake, fixture) = world().await;
    let shared = &fixture.shared;
    let first = sign_in(shared, &fake, "org-a").await;
    let second = sign_in(shared, &fake, "org-b").await;
    for account in [first, second] {
        sync::sync(shared, account, IssueScope::Unstarted)
            .await
            .unwrap();
    }
    let read = |account| {
        handle(
            shared,
            R::IssuesCached {
                account,
                filter: TrackerFilter {
                    scope: IssueScope::Unstarted,
                    ..TrackerFilter::default()
                },
            },
        )
    };
    let Response::Integrations(IntegrationsResponse::Issues { issues: all, .. }) =
        read(None).await.unwrap()
    else {
        panic!("expected issues")
    };
    assert!(all.iter().any(|issue| issue.account == Some(first.into())));
    assert!(all.iter().any(|issue| issue.account == Some(second.into())));
    let Response::Integrations(IntegrationsResponse::Issues { issues, .. }) = read(Some(
        ensemblr_core::integrations::TrackerAccountRef::Linear(second),
    ))
    .await
    .unwrap() else {
        panic!("expected issues")
    };
    assert_eq!(issues.len(), 1);
    assert!(
        issues
            .iter()
            .all(|issue| issue.account == Some(second.into()))
    );
    assert!(issues.len() < all.len());
}
