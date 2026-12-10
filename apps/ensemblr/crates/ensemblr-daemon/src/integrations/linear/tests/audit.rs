//! Regressions for Linear refreshes, account replacement and wire notices.

use std::time::Duration;

use ensemblr_linear::fake::Failure as FakeFailure;
use ensemblr_protocol::{LinearFilter, LinearScope};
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
    sync::sync(shared, account, LinearScope::Unstarted)
        .await
        .unwrap();
    let timestamp = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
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

/// A delta that needs a fifth page leaves the cache alone and makes even
/// the persisted Unstarted scope stale.
#[tokio::test(flavor = "multi_thread")]
async fn delta_overflow_requires_a_full_sync_on_the_next_read() {
    let (fake, fixture) = world().await;
    let shared = &fixture.shared;
    let account = sign_in(shared, &fake, "org-a").await;
    sync::sync(shared, account, LinearScope::Unstarted)
        .await
        .unwrap();
    let before = backlog(shared);
    let timestamp = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    let issues = (0..201)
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
        .collect();
    fake.seed(org("org-a", "Acme", "team-a", issues));

    linear::refresh(shared, false).await;
    assert_eq!(backlog(shared), before);
    linear::refresh(shared, false).await;
    assert_eq!(backlog(shared).len(), 201);
}

/// A failed delta leaves the scope and Backlog untouched. Its rate limit
/// keeps later calls for this account local without affecting another account.
#[tokio::test(flavor = "multi_thread")]
async fn failed_delta_serves_cache_and_later_calls_obey_the_accounts_reset() {
    let (fake, fixture) = world().await;
    let shared = &fixture.shared;
    let acme = sign_in(shared, &fake, "org-a").await;
    let bolt = sign_in(shared, &fake, "org-b").await;
    sync::sync(shared, acme, LinearScope::Unstarted)
        .await
        .unwrap();
    sync::sync(shared, bolt, LinearScope::Unstarted)
        .await
        .unwrap();
    let reset_at_ms = linear::now_ms() + 60_000;
    fake.fail("org-a", FakeFailure::RateLimited { reset_at_ms });
    let before = backlog(shared);
    let mut feed = follow(shared);

    assert_eq!(
        sync::each(shared, &[acme], LinearScope::Unstarted, false).await,
        [(acme, Ok(false))]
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
    sync::sync(shared, account, LinearScope::Unstarted)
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
    let written = tokio::time::timeout(Duration::from_secs(5), async {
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
    sync::sync(shared, account, LinearScope::Unstarted)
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
    let (installed, ()) = tokio::time::timeout(Duration::from_secs(5), async {
        tokio::join!(signing, check_wait)
    })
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
    let get = |force| handle(shared, R::LinearMetadata { account, force });
    let before = get(false).await.unwrap();
    let mut edited = org("org-a", "Acme", "team-a", Vec::new());
    edited.teams[0].name = "Platform".to_owned();
    fake.seed(edited);
    assert_eq!(get(false).await.unwrap(), before);
    assert_ne!(get(true).await.unwrap(), before);
}

/// A quiet request adds no notice. Repeated failures on an ordinary read
/// post only one notice for the same account and problem.
#[tokio::test(flavor = "multi_thread")]
async fn narrowed_notices_are_quiet_on_ticks_and_deduplicated_on_reads() {
    let (fake, fixture) = world().await;
    let shared = &fixture.shared;
    let account = sign_in(shared, &fake, "org-a").await;
    sync::sync(shared, account, LinearScope::Unstarted)
        .await
        .unwrap();
    let mut feed = follow(shared);
    fake.fail("org-a", FakeFailure::Http500);
    let get = |quiet| {
        handle(
            shared,
            R::LinearIssues {
                filter: LinearFilter {
                    account: Some(account),
                    ..LinearFilter::default()
                },
                force: true,
                quiet,
            },
        )
    };

    get(true).await.unwrap();
    assert_eq!(
        notices(&mut feed),
        [] as [ensemblr_protocol::IntegrationsNotice; 0]
    );
    get(false).await.unwrap();
    get(false).await.unwrap();
    assert_eq!(notices(&mut feed).len(), 1);
}
