//! The Backlog's GitHub side through the socket (phase 14 plan §4, tests
//! 12 and 13): a repository with Issues off is no issues and no banner, a
//! `gh` failure keeps the cached rows and says how per source, a forced
//! refresh always asks `gh`, the remote's repository by default and the
//! default or `upstream` one with `show_upstream_issues`; a dismissal
//! leaves the issue off this Machine's Backlog without asking anyone; a
//! Workspace from an issue takes it off and seeds its first message; and
//! a Linear issue with no account here is refused. The fake `gh` stands in
//! for GitHub; nothing reaches the network.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use ensemblr_client::integrations::{
    IntegrationsFailure, SourceFreshness, SourceProblem, TrackerSource, TrackersEvent,
};
use ensemblr_client::{Client, ClientError};
use ensemblr_core::ProjectId;
use ensemblr_core::attachment::AttachmentKind;
use ensemblr_core::integrations::{LinearAccountId, LinearIssueId, TrackerIssue, TrackerKey};
use ensemblr_daemon::Daemon;
use ensemblr_protocol::{Failure, ReviewFailure, SourceRequest};
use support::{Fixture, git, new_workspace, path};
use tokio::time::timeout;

/// Long enough for a slow machine, short enough that a hang fails the test.
const PATIENCE: Duration = Duration::from_secs(20);

/// A daemon on `fixture` and a client of it, through the socket.
async fn daemon(fixture: &Fixture) -> (Daemon, Client) {
    let daemon = Daemon::start(fixture.config()).await.unwrap();
    let client = Client::connect(daemon.socket(), "trackers tests")
        .await
        .unwrap();
    (daemon, client)
}

/// Points `repo`'s remote `remote` at GitHub's `slug`, while git still
/// fetches from the fixture's own origin: nothing reaches GitHub.
fn on_github(fixture: &Fixture, repo: &Path, remote: &str, slug: &str) {
    let url = format!("https://github.com/{slug}.git");
    if remote == "origin" {
        git(repo, &["remote", "set-url", "origin", &url]);
    } else {
        git(repo, &["remote", "add", remote, &url]);
    }
    let key = format!("url.{}.insteadOf", path(&fixture.origin));
    git(repo, &["config", "--add", &key, &url]);
}

/// Another clone of the fixture's origin, under `src/<name>`.
fn clone(fixture: &Fixture, name: &str) -> PathBuf {
    let dest = fixture.temp.path().join("src").join(name);
    git(
        fixture.temp.path(),
        &["clone", "--quiet", path(&fixture.origin), path(&dest)],
    );
    dest
}

/// The fake `gh`'s issue list for `slug`.
fn issues(fixture: &Fixture, slug: &str, list: &[(u64, &str)]) {
    let json: Vec<_> = list
        .iter()
        .map(|(number, title)| {
            serde_json::json!({
                "number": number,
                "title": title,
                "url": format!("https://github.com/{slug}/issues/{number}"),
                "labels": [{"name": "bug"}],
                "updatedAt": format!("2026-10-2{number}T10:00:00Z"),
                "author": {"login": "octocat"},
            })
        })
        .collect();
    let file = fixture
        .gh
        .join(format!("issues-{}.json", slug.replace('/', "-")));
    fs::write(file, serde_json::Value::Array(json).to_string()).unwrap();
}

/// How many times the fake `gh` was asked for an issue list.
fn lists(fixture: &Fixture) -> usize {
    fs::read_to_string(fixture.gh.join("log"))
        .unwrap_or_default()
        .lines()
        .filter(|line| line.starts_with("issue list"))
        .count()
}

/// The Backlog as a new subscription has it.
async fn backlog(client: &Client) -> (Vec<TrackerIssue>, Vec<SourceFreshness>) {
    let feed = client.subscribe_trackers().await.unwrap();
    (feed.issues().to_vec(), feed.freshness().to_vec())
}

fn github(repo: &str, number: u64) -> TrackerKey {
    TrackerKey::Github {
        repo: repo.to_owned(),
        number,
    }
}

fn keys(issues: &[TrackerIssue]) -> Vec<TrackerKey> {
    let mut keys: Vec<TrackerKey> = issues.iter().map(|issue| issue.key.clone()).collect();
    keys.sort_by_key(|key| format!("{key:?}"));
    keys
}

fn source_of(freshness: &[SourceFreshness], project: ProjectId) -> Option<&SourceFreshness> {
    freshness.iter().find(|source| {
        matches!(&source.source, TrackerSource::Github { project: of, .. } if *of == project)
    })
}

#[tokio::test(flavor = "multi_thread")]
async fn each_repository_s_issues_fill_the_backlog_and_its_failures_stay_its_own() {
    let fixture = Fixture::new();
    on_github(&fixture, &fixture.root, "origin", "octocat/demo");
    let quiet = clone(&fixture, "quiet");
    on_github(&fixture, &quiet, "origin", "octocat/quiet");
    let broken = clone(&fixture, "broken");
    on_github(&fixture, &broken, "origin", "octocat/broken");
    issues(&fixture, "octocat/demo", &[(1, "First"), (2, "Second")]);
    issues(&fixture, "octocat/broken", &[(7, "Kept")]);
    fs::write(fixture.gh.join("disabled"), "octocat/quiet\n").unwrap();
    let (daemon, client) = daemon(&fixture).await;
    let demo = client.add_project(fixture.root.clone()).await.unwrap().id;
    let quiet = client.add_project(quiet).await.unwrap().id;
    let broken = client.add_project(broken).await.unwrap().id;

    client.refresh_trackers(true).await.unwrap();
    let (shown, freshness) = backlog(&client).await;
    assert_eq!(
        keys(&shown),
        [
            github("octocat/broken", 7),
            github("octocat/demo", 1),
            github("octocat/demo", 2)
        ]
    );
    let first = shown
        .iter()
        .find(|issue| issue.key == github("octocat/demo", 1));
    assert_eq!(first.unwrap().takers, [demo]);
    assert_eq!(first.unwrap().identifier, "#1");
    let quiet_source = source_of(&freshness, quiet).unwrap();
    assert!(quiet_source.fetched_at.is_some());
    assert_eq!(
        quiet_source.failure, None,
        "issues turned off are no failure"
    );

    fs::write(
        fixture.gh.join("issues-octocat-broken.fail"),
        "To get started with GitHub CLI, please run:  gh auth login\n",
    )
    .unwrap();
    let before = lists(&fixture);
    let after = client.refresh_trackers(true).await.unwrap();
    assert_eq!(
        lists(&fixture),
        before + 3,
        "a forced refresh asks every repository"
    );
    let failed = source_of(&after, broken).unwrap();
    assert_eq!(failed.failure, Some(SourceProblem::GhNotAuthenticated));
    assert!(failed.failure_since.is_some());
    assert_eq!(source_of(&after, demo).unwrap().failure, None);
    let (kept, _) = backlog(&client).await;
    assert!(
        kept.iter()
            .any(|issue| issue.key == github("octocat/broken", 7)),
        "a failed source keeps its cached rows"
    );

    client.refresh_trackers(true).await.unwrap();
    assert_eq!(lists(&fixture), before + 6);
    drop(client);
    daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_fork_reads_its_remote_s_issues_and_upstream_s_only_when_asked() {
    let fixture = Fixture::new();
    on_github(&fixture, &fixture.root, "origin", "octocat/demo");
    on_github(&fixture, &fixture.root, "upstream", "upstream/demo");
    issues(&fixture, "octocat/demo", &[(1, "Ours")]);
    issues(&fixture, "upstream/demo", &[(2, "Theirs")]);
    issues(&fixture, "elsewhere/demo", &[(3, "The default")]);
    let (daemon, client) = daemon(&fixture).await;
    client.add_project(fixture.root.clone()).await.unwrap();

    client.refresh_trackers(true).await.unwrap();
    assert_eq!(keys(&backlog(&client).await.0), [github("octocat/demo", 1)]);

    let settings = fixture.root.join(".ensemblr/settings.toml");
    let mut text = fs::read_to_string(&settings).unwrap_or_default();
    text.push_str("\n[git]\nshow_upstream_issues = true\n");
    fs::write(&settings, text).unwrap();
    client.refresh_trackers(true).await.unwrap();
    assert_eq!(
        keys(&backlog(&client).await.0),
        [github("upstream/demo", 2)]
    );

    fs::write(fixture.gh.join("default-repo"), "elsewhere/demo\n").unwrap();
    client.refresh_trackers(true).await.unwrap();
    assert_eq!(
        keys(&backlog(&client).await.0),
        [github("elsewhere/demo", 3)]
    );
    drop(client);
    daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn an_upstream_issue_keeps_its_repository_when_the_fork_has_the_same_number() {
    let fixture = Fixture::new();
    on_github(&fixture, &fixture.root, "origin", "octocat/fork");
    on_github(&fixture, &fixture.root, "upstream", "octocat/upstream");
    issues(&fixture, "octocat/fork", &[(7, "Wrong fork issue")]);
    issues(&fixture, "octocat/upstream", &[(7, "Fix upstream")]);
    fixture.issue_in("octocat/fork", 7, "Wrong fork issue", "wrong body");
    fixture.issue_in("octocat/upstream", 7, "Fix upstream", "right body");
    let settings = fixture.root.join(".ensemblr/settings.toml");
    let mut text = fs::read_to_string(&settings).unwrap_or_default();
    text.push_str("\n[git]\nshow_upstream_issues = true\n");
    fs::write(settings, text).unwrap();
    let (first_daemon, client) = daemon(&fixture).await;
    let project = client.add_project(fixture.root.clone()).await.unwrap().id;
    client.refresh_trackers(true).await.unwrap();
    assert_eq!(
        keys(&backlog(&client).await.0),
        [github("octocat/upstream", 7)]
    );
    drop(client);
    first_daemon.shutdown().await;

    let (daemon, client) = daemon(&fixture).await;
    assert_eq!(
        keys(&backlog(&client).await.0),
        [github("octocat/upstream", 7)],
        "the upstream card comes from the persisted cache after restart"
    );

    let spoofed = client
        .create_workspace(new_workspace(
            project,
            SourceRequest::Issue {
                repo: Some("octocat/fork".to_owned()),
                number: 7,
            },
        ))
        .await;
    assert!(matches!(
        spoofed,
        Err(ClientError::Daemon(Failure::InvalidRequest { field }))
            if field == "source.repo"
    ));

    let created = client
        .create_workspace(new_workspace(
            project,
            SourceRequest::Issue {
                repo: Some("octocat/upstream".to_owned()),
                number: 7,
            },
        ))
        .await
        .unwrap();
    assert_eq!(backlog(&client).await.0, Vec::new());
    let seed = client.issue_seed(created.summary.id).await.unwrap();
    let [attachment] = seed.attachments.as_slice() else {
        panic!("{:?}", seed.attachments);
    };
    assert_eq!(attachment.kind, AttachmentKind::GithubIssue);
    assert_eq!(
        attachment.path.to_string_lossy(),
        "https://github.com/octocat/upstream/issues/7"
    );
    let calls = fs::read_to_string(fixture.gh.join("log")).unwrap();
    assert!(
        calls
            .lines()
            .filter(|call| call.starts_with("issue view 7"))
            .all(|call| call.contains("--repo octocat/upstream")),
        "{calls}"
    );
    drop(client);
    daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_dismissal_leaves_the_issue_off_this_machine_s_backlog_and_asks_nobody() {
    let fixture = Fixture::new();
    on_github(&fixture, &fixture.root, "origin", "octocat/demo");
    issues(&fixture, "octocat/demo", &[(1, "First"), (2, "Second")]);
    let (daemon, client) = daemon(&fixture).await;
    client.add_project(fixture.root.clone()).await.unwrap();
    client.refresh_trackers(true).await.unwrap();
    let mut feed = client.subscribe_trackers().await.unwrap();
    assert_eq!(feed.issues().len(), 2);
    let asked = fs::read_to_string(fixture.gh.join("log")).unwrap();

    client
        .dismiss_tracker_issue(github("octocat/demo", 1))
        .await
        .unwrap();
    let removed = loop {
        match timeout(PATIENCE, feed.next()).await.unwrap().unwrap() {
            TrackersEvent::Changed { removed, .. } if !removed.is_empty() => break removed,
            _ => {}
        }
    };
    assert_eq!(removed, [github("octocat/demo", 1)]);
    assert_eq!(
        fs::read_to_string(fixture.gh.join("log")).unwrap(),
        asked,
        "nothing reaches the tracker"
    );
    assert_eq!(keys(&backlog(&client).await.0), [github("octocat/demo", 2)]);

    client
        .restore_tracker_issue(github("octocat/demo", 1))
        .await
        .unwrap();
    let upserts = loop {
        match timeout(PATIENCE, feed.next()).await.unwrap().unwrap() {
            TrackersEvent::Changed { upserts, .. } if !upserts.is_empty() => break upserts,
            _ => {}
        }
    };
    assert_eq!(keys(&upserts), [github("octocat/demo", 1)]);
    drop(feed);
    drop(client);
    daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_workspace_from_an_issue_takes_it_off_the_backlog_and_seeds_its_first_message() {
    let fixture = Fixture::new();
    on_github(&fixture, &fixture.root, "origin", "octocat/demo");
    issues(
        &fixture,
        "octocat/demo",
        &[(1, "Fix the parser"), (2, "Second")],
    );
    fixture.issue(1, "Fix the parser");
    let (daemon, client) = daemon(&fixture).await;
    let project = client.add_project(fixture.root.clone()).await.unwrap().id;
    client.refresh_trackers(true).await.unwrap();

    let created = client
        .create_workspace(new_workspace(
            project,
            SourceRequest::Issue {
                repo: Some("octocat/demo".to_owned()),
                number: 1,
            },
        ))
        .await
        .unwrap();
    let workspace = created.summary.id;
    assert_eq!(keys(&backlog(&client).await.0), [github("octocat/demo", 2)]);

    let seed = client.issue_seed(workspace).await.unwrap();
    assert_eq!(
        seed.prompt,
        "Work on #1: Fix the parser. The issue is attached."
    );
    let [attachment] = seed.attachments.as_slice() else {
        panic!("{:?}", seed.attachments);
    };
    // The chip a `#` pick attaches: a link to the issue's page.
    assert_eq!(attachment.kind, AttachmentKind::GithubIssue);
    assert_eq!(attachment.name, "#1");
    assert_eq!(
        attachment.path.to_string_lossy(),
        "https://github.com/octocat/demo/issues/1"
    );

    let plain = client
        .create_workspace(new_workspace(project, SourceRequest::DefaultBranch))
        .await
        .unwrap();
    assert!(matches!(
        client.issue_seed(plain.summary.id).await,
        Err(ClientError::Daemon(Failure::Integrations(
            IntegrationsFailure::NoLinkedIssue
        )))
    ));
    drop(client);
    daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_linear_issue_whose_organization_has_no_account_here_is_refused() {
    let fixture = Fixture::new();
    let (daemon, client) = daemon(&fixture).await;
    let project = client.add_project(fixture.root.clone()).await.unwrap().id;

    let refused = client
        .create_workspace(new_workspace(
            project,
            SourceRequest::LinearIssue {
                account: LinearAccountId::from_uuid(uuid::Uuid::from_u128(9)),
                issue: LinearIssueId::new("issue-1"),
            },
        ))
        .await;

    assert!(
        matches!(
            refused,
            Err(ClientError::Daemon(Failure::Integrations(
                IntegrationsFailure::LinearNotConnected
            )))
        ),
        "{refused:?}"
    );
    drop(client);
    daemon.shutdown().await;
}

/// A clone whose cache is behind asks its forge once before refusing an issue.
#[tokio::test(flavor = "multi_thread")]
async fn a_github_issue_the_cache_misses_is_refreshed_then_taken() {
    let fixture = Fixture::new();
    on_github(&fixture, &fixture.root, "origin", "octocat/demo");
    issues(&fixture, "octocat/demo", &[]);
    fixture.issue(3, "Just opened");
    let (daemon, client) = daemon(&fixture).await;
    let project = client.add_project(fixture.root.clone()).await.unwrap().id;
    client.refresh_trackers(true).await.unwrap();
    issues(&fixture, "octocat/demo", &[(3, "Just opened")]);

    client
        .create_workspace(new_workspace(
            project,
            SourceRequest::Issue {
                repo: Some("octocat/demo".to_owned()),
                number: 3,
            },
        ))
        .await
        .unwrap();
    drop(client);
    daemon.shutdown().await;
}

/// One refresh that doesn't bring the issue still refuses it: the cache holds
/// only unassigned open issues of this repository.
#[tokio::test(flavor = "multi_thread")]
async fn an_issue_a_refresh_doesnt_bring_is_still_refused() {
    let fixture = Fixture::new();
    on_github(&fixture, &fixture.root, "origin", "octocat/demo");
    issues(&fixture, "octocat/demo", &[(1, "First")]);
    let (daemon, client) = daemon(&fixture).await;
    let project = client.add_project(fixture.root.clone()).await.unwrap().id;
    client.refresh_trackers(true).await.unwrap();
    let asked = lists(&fixture);

    let refused = client
        .create_workspace(new_workspace(
            project,
            SourceRequest::Issue {
                repo: Some("octocat/demo".to_owned()),
                number: 9,
            },
        ))
        .await;
    assert!(
        matches!(
            refused,
            Err(ClientError::Daemon(Failure::IssueNotOpen { number: 9 }))
        ),
        "{refused:?}"
    );
    assert_eq!(lists(&fixture), asked + 1, "the forge is asked once more");
    drop(client);
    daemon.shutdown().await;
}

/// A fork's fresh clone has neither the personal setting nor the remote that
/// made another Machine list the upstream's issue; the forge's word on the
/// fork's parent is what takes it.
#[tokio::test(flavor = "multi_thread")]
async fn a_fork_takes_an_upstream_issue_on_a_fresh_clone() {
    let fixture = Fixture::new();
    on_github(&fixture, &fixture.root, "origin", "octocat/fork");
    issues(&fixture, "octocat/fork", &[]);
    issues(&fixture, "octocat/upstream", &[(7, "Fix upstream")]);
    fixture.issue_in("octocat/upstream", 7, "Fix upstream", "right body");
    fs::write(
        fixture.gh.join("parent-octocat-fork.json"),
        r#"{"parent":{"name":"upstream","owner":{"login":"octocat"}}}"#,
    )
    .unwrap();
    let (daemon, client) = daemon(&fixture).await;
    let project = client.add_project(fixture.root.clone()).await.unwrap().id;

    client
        .create_workspace(new_workspace(
            project,
            SourceRequest::Issue {
                repo: Some("octocat/upstream".to_owned()),
                number: 7,
            },
        ))
        .await
        .unwrap();
    drop(client);
    daemon.shutdown().await;
}

/// A refresh that fails says what the forge's CLI did, not that the request
/// was wrong.
#[tokio::test(flavor = "multi_thread")]
async fn a_refresh_that_fails_says_why() {
    let fixture = Fixture::new();
    on_github(&fixture, &fixture.root, "origin", "octocat/demo");
    fs::write(
        fixture.gh.join("issues-octocat-demo.fail"),
        "To get started with GitHub CLI, please run: gh auth login",
    )
    .unwrap();
    let (daemon, client) = daemon(&fixture).await;
    let project = client.add_project(fixture.root.clone()).await.unwrap().id;

    let refused = client
        .create_workspace(new_workspace(
            project,
            SourceRequest::Issue {
                repo: Some("octocat/demo".to_owned()),
                number: 3,
            },
        ))
        .await;

    assert!(
        matches!(
            refused,
            Err(ClientError::Daemon(Failure::Review(
                ReviewFailure::GhNotAuthenticated
            )))
        ),
        "{refused:?}"
    );
    drop(client);
    daemon.shutdown().await;
}
