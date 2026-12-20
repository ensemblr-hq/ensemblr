//! Linear through the socket, against the fake (phase 14 plan §4 tests
//! 1–5, 8 and 11): signing in with PKCE, two organizations merged and
//! both with an `ENG-1`, the ambiguous identifier refused, a failing
//! account narrowing the list and then needing to reconnect, one refresh
//! under ten callers, and images only from the uploads host, kept `0600`,
//! their signatures never reaching the app. Nothing here reaches Linear.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use std::os::unix::fs::PermissionsExt as _;
use std::time::Duration;

use ensemblr_client::integrations::{
    IntegrationsEvent, IntegrationsFailure, IntegrationsNotice, IssueScope, TrackerAccountState,
    TrackerFilter, TrackerProblem,
};
use ensemblr_client::{Client, ClientError};
use ensemblr_core::integrations::{LinearAccountId, TrackerKey};
use ensemblr_daemon::{Config, Daemon, IntegrationsConfig, StoreChoice};
use ensemblr_linear::fake::{Failure, FakeLinear, Issue, Organization, Team};
use ensemblr_protocol::Failure as DaemonFailure;
use support::Fixture;
use tokio::time::timeout;

/// Long enough for a slow machine, short enough that a hang fails.
const PATIENCE: Duration = Duration::from_secs(30);

fn issue(id: &str, identifier: &str, team: &str, state: &str) -> Issue {
    Issue {
        id: id.to_owned(),
        identifier: identifier.to_owned(),
        team_id: team.to_owned(),
        title: format!("Work on {identifier}"),
        state_type: state.to_owned(),
        priority: 1,
        updated_at: "2026-10-20T00:00:00.000Z".to_owned(),
    }
}

fn org(id: &str, name: &str, team: &str, issues: Vec<Issue>) -> Organization {
    Organization {
        id: id.to_owned(),
        name: name.to_owned(),
        url_key: name.to_lowercase(),
        viewer: (format!("{id}-viewer"), format!("{name} viewer")),
        teams: vec![Team {
            id: team.to_owned(),
            key: "ENG".to_owned(),
            name: "Engineering".to_owned(),
        }],
        issues,
    }
}

struct World {
    fake: FakeLinear,
    fixture: Fixture,
    daemon: Daemon,
    client: Client,
}

/// A daemon on the fake, which holds Acme and Bolt, both with an `ENG-1`.
async fn world() -> World {
    let fake = FakeLinear::start().await.unwrap();
    fake.seed(org(
        "org-a",
        "Acme",
        "team-a",
        vec![
            issue("a-1", "ENG-1", "team-a", "unstarted"),
            issue("a-2", "ENG-2", "team-a", "started"),
        ],
    ));
    fake.seed(org(
        "org-b",
        "Bolt",
        "team-b",
        vec![issue("b-1", "ENG-1", "team-b", "backlog")],
    ));
    let fixture = Fixture::new();
    let config = Config {
        integrations: IntegrationsConfig {
            kaneo: ensemblr_kaneo::Endpoints::cloud(),
            linear: Some(fake.endpoints()),
            secret_store: StoreChoice::Memory,
        },
        ..fixture.config()
    };
    let daemon = Daemon::start(config).await.unwrap();
    let client = Client::connect(daemon.socket(), "linear test")
        .await
        .unwrap();
    World {
        fake,
        fixture,
        daemon,
        client,
    }
}

impl World {
    /// Signs in to `organization`, playing the browser.
    async fn sign_in(&self, organization: &str) -> LinearAccountId {
        self.fake.sign_in_to(organization);
        let started = self.client.linear_sign_in().await.unwrap();
        let (signed, browsed) = tokio::join!(
            self.client.await_linear_sign_in(started.attempt),
            self.fake.browse(&started.url)
        );
        assert_eq!(browsed, Ok(200));
        let account = signed.unwrap();
        assert_eq!(account.state, TrackerAccountState::Connected);
        account.id
    }
}

fn refused(error: ClientError) -> IntegrationsFailure {
    match error {
        ClientError::Daemon(DaemonFailure::Integrations(failure)) => failure,
        other => panic!("{other:?}"),
    }
}

fn window() -> TrackerFilter {
    TrackerFilter {
        scope: IssueScope::Window,
        ..TrackerFilter::default()
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_pkce_sign_in_connects_the_organization_and_its_token_reads_it() {
    let world = world().await;
    let before = world.client.integrations_overview().await.unwrap();
    assert!(before.linear_client_id && before.linear.is_empty());
    let account = world.sign_in("org-a").await;
    let info = world.client.integrations_overview().await.unwrap();
    assert_eq!(info.linear.len(), 1);
    assert_eq!(info.linear[0].organization_name, "Acme");
    assert_eq!(info.linear[0].viewer_name, "Acme viewer");

    let detail = world
        .client
        .linear_issue(Some(account.into()), "ENG-1")
        .await
        .unwrap();
    assert_eq!(
        detail.issue.owner.as_ref().map(|owner| owner.name.as_str()),
        Some("Acme")
    );
    assert_eq!(detail.state_name, "Todo");
    let graphql: Vec<_> = world
        .fake
        .requests()
        .into_iter()
        .filter(|request| request.path == "/graphql")
        .collect();
    assert!(
        graphql
            .iter()
            .all(|request| request.organization.as_deref() == Some("org-a"))
    );

    let reconnected = world.sign_in("org-a").await;
    assert_eq!(reconnected, account);
    assert_eq!(
        world
            .client
            .integrations_overview()
            .await
            .unwrap()
            .linear
            .len(),
        1
    );

    let signed_out = world.client.linear_sign_out(account).await.unwrap();
    assert_eq!(signed_out.linear.len(), 0);
    assert!(
        world
            .fake
            .requests()
            .iter()
            .any(|request| request.path == "/oauth/revoke")
    );
    let gone = world
        .client
        .linear_issue(Some(account.into()), "ENG-1")
        .await;
    assert_eq!(
        refused(gone.unwrap_err()),
        IntegrationsFailure::LinearNotConnected
    );
    world.daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_canceled_sign_in_fails_its_wait() {
    let world = world().await;
    let started = world.client.linear_sign_in().await.unwrap();
    let (waited, canceled) =
        tokio::join!(world.client.await_linear_sign_in(started.attempt), async {
            tokio::time::sleep(Duration::from_millis(100)).await;
            world.client.cancel_linear_sign_in(started.attempt).await
        });
    canceled.unwrap();
    assert_eq!(
        refused(waited.unwrap_err()),
        IntegrationsFailure::LinearSignInCanceled
    );
    world.daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn two_organizations_merge_and_an_identifier_in_both_is_refused() {
    let world = world().await;
    let acme = world.sign_in("org-a").await;
    let bolt = world.sign_in("org-b").await;
    let unstarted = TrackerFilter {
        scope: IssueScope::Unstarted,
        ..TrackerFilter::default()
    };
    let merged = world.client.linear_issues(unstarted).await.unwrap();
    assert_eq!(merged.narrowed.len(), 0);
    let mut tagged: Vec<(String, String)> = merged
        .issues
        .iter()
        .map(|issue| {
            (
                issue
                    .owner
                    .as_ref()
                    .map(|owner| owner.name.clone())
                    .unwrap(),
                issue.identifier.clone(),
            )
        })
        .collect();
    tagged.sort();
    assert_eq!(
        tagged,
        [
            ("Acme".to_owned(), "ENG-1".to_owned()),
            ("Bolt".to_owned(), "ENG-1".to_owned())
        ]
    );
    assert!(
        merged
            .issues
            .iter()
            .all(|issue| matches!(issue.key, TrackerKey::Linear { .. }))
    );

    let ambiguous = world.client.linear_issue(None, "ENG-1").await.unwrap_err();
    assert_eq!(
        refused(ambiguous),
        IntegrationsFailure::LinearAmbiguousAccount {
            accounts: vec![acme, bolt]
        }
    );
    let named = world
        .client
        .linear_issue(Some(bolt.into()), "ENG-1")
        .await
        .unwrap();
    assert_eq!(
        named.issue.owner.as_ref().map(|owner| owner.name.as_str()),
        Some("Bolt")
    );
    let unique = world.client.linear_issue(None, "ENG-2").await.unwrap();
    assert_eq!(unique.issue.account, Some(acme.into()));
    world.daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_failing_account_narrows_the_list_and_a_refused_refresh_needs_reconnecting() {
    let world = world().await;
    let mut feed = world.client.subscribe_integrations().await.unwrap();
    world.sign_in("org-a").await;
    let bolt = world.sign_in("org-b").await;
    world.fake.fail("org-b", Failure::Http500);
    let narrowed = world.client.linear_issues(window()).await.unwrap();
    assert!(
        narrowed
            .issues
            .iter()
            .all(|issue| issue.owner.as_ref().map(|owner| owner.name.as_str()) == Some("Acme"))
    );
    assert_eq!(narrowed.issues.len(), 2);
    assert_eq!(narrowed.narrowed.len(), 1);
    assert_eq!(narrowed.narrowed[0].account, bolt);
    assert_eq!(narrowed.narrowed[0].problem, TrackerProblem::Unreachable);

    world.fake.fail("org-b", Failure::Auth);
    let again = world.client.linear_issues(window()).await.unwrap();
    assert_eq!(again.narrowed[0].problem, TrackerProblem::ReconnectRequired);
    let info = world.client.integrations_overview().await.unwrap();
    let state = info
        .linear
        .iter()
        .find(|account| account.id == bolt)
        .unwrap()
        .state;
    assert_eq!(state, TrackerAccountState::ReconnectRequired);

    world.fake.heal("org-b");
    let still = world.client.linear_issues(window()).await.unwrap();
    assert_eq!(still.narrowed[0].problem, TrackerProblem::ReconnectRequired);
    assert!(
        still
            .issues
            .iter()
            .all(|issue| issue.account != Some(bolt.into()))
    );

    let mut heard_narrowed = false;
    let mut heard_reconnect = false;
    while !(heard_narrowed && heard_reconnect) {
        match timeout(PATIENCE, feed.next()).await.unwrap().unwrap() {
            IntegrationsEvent::Notice {
                notice: IntegrationsNotice::LinearNarrowed { failures },
                ..
            } => heard_narrowed |= failures.iter().any(|failure| failure.account == bolt),
            IntegrationsEvent::Changed(info) => {
                heard_reconnect |= info.linear.iter().any(|account| {
                    account.id == bolt && account.state == TrackerAccountState::ReconnectRequired
                });
            }
            _ => {}
        }
    }
    world.daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
///
/// A day on: the fake refuses the access token, the daemon refreshes.
/// Past the old refresh token's replay: only the stored new one works.
async fn ten_callers_with_an_expired_token_refresh_it_once_and_the_new_refresh_token_works() {
    let world = world().await;
    let acme = world.sign_in("org-a").await;
    world
        .client
        .linear_issue(Some(acme.into()), "ENG-1")
        .await
        .unwrap();
    let before = world.fake.refreshes();
    world.fake.advance(Duration::from_hours(25));
    let mut calls = tokio::task::JoinSet::new();
    for _ in 0..10 {
        let client = world.client.clone();
        calls.spawn(async move { client.linear_issue(Some(acme.into()), "ENG-1").await });
    }
    while let Some(answered) = calls.join_next().await {
        answered.unwrap().unwrap();
    }
    assert_eq!(world.fake.refreshes(), before + 1);
    world.fake.advance(Duration::from_hours(25));
    world
        .client
        .linear_issue(Some(acme.into()), "ENG-1")
        .await
        .unwrap();
    assert_eq!(world.fake.refreshes(), before + 2);
    let info = world.client.integrations_overview().await.unwrap();
    assert_eq!(info.linear[0].state, TrackerAccountState::Connected);
    world.daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn images_come_only_from_the_uploads_host_kept_private_and_unsigned() {
    let world = world().await;
    let acme = world.sign_in("org-a").await;
    let endpoints = world.fake.endpoints();
    let image = format!("http://{}/uploads/acme/shot.png", endpoints.uploads_host);
    world.fake.upload("acme/shot.png", b"\x89PNG".to_vec());
    world.fake.describe(
        "a-1",
        &format!("Look: ![shot]({image}?signature=s3cret&expires=9)"),
    );

    let detail = world
        .client
        .linear_issue(Some(acme.into()), "ENG-1")
        .await
        .unwrap();
    let description = detail.description.unwrap();
    assert!(
        description.contains(&image) && !description.contains("s3cret"),
        "{description}"
    );

    let path = world
        .client
        .linear_asset(acme, &format!("{image}?signature=s3cret"))
        .await
        .unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), b"\x89PNG");
    let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600);
    assert!(!path.to_string_lossy().contains("s3cret"));

    let elsewhere = world
        .client
        .linear_asset(acme, "https://example.com/uploads/shot.png")
        .await
        .unwrap_err();
    assert_eq!(
        refused(elsewhere),
        IntegrationsFailure::LinearAssetHostRefused
    );
    let uploads = world
        .fake
        .requests()
        .into_iter()
        .filter(|request| request.path.starts_with("/uploads/"))
        .count();
    assert_eq!(uploads, 1);
    world.daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_workspace_from_a_linear_issue_names_its_organization_and_its_branch_the_identifier() {
    use ensemblr_client::{NewWorkspace, SourceRequest};
    use ensemblr_core::integrations::LinearIssueId;
    let world = world().await;
    let acme = world.sign_in("org-a").await;
    let project = world.client.add_project(&world.fixture.root).await.unwrap();
    let created = world
        .client
        .create_workspace(NewWorkspace {
            id: None,
            project: project.id,
            source: SourceRequest::LinearIssue {
                account: acme,
                issue: LinearIssueId::new("a-1"),
            },
            base: None,
            name: None,
            prompt: None,
        })
        .await
        .unwrap();
    assert!(
        created.summary.branch.as_str().contains("eng-1"),
        "{:?}",
        created.summary.branch
    );
    world.daemon.shutdown().await;
}

/// Verifies Kaneo sign-out returns the overview expected by the real socket client.
#[tokio::test]
async fn kaneo_sign_out_returns_the_clients_expected_overview() {
    let fake = ensemblr_kaneo::fake::FakeKaneo::start().await.unwrap();
    fake.sign_in_to(serde_json::json!({"id":"user","name":"User","email":"user@example.test","managedProfileFields":[]}));
    let fixture = Fixture::new();
    let daemon = Daemon::start(fixture.config()).await.unwrap();
    let client = Client::connect(daemon.socket(), "kaneo sign-out test")
        .await
        .unwrap();
    let account = client
        .kaneo_connect(
            fake.endpoints.web.clone(),
            None,
            ensemblr_protocol::SecretValue::new("fixture-value".into()),
        )
        .await
        .unwrap();
    let info = client.kaneo_sign_out(account.id).await.unwrap();
    assert_eq!(info.kaneo.len(), 0);
    daemon.shutdown().await;
}
