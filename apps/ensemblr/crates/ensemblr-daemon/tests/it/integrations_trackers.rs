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

use crate::support::PATIENCE;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use crate::support::{Fixture, git, git_out, new_workspace, path};
use ensemblr_client::integrations::{
    IntegrationsFailure, SourceFreshness, SourceProblem, TrackerSource, TrackersEvent, TrackersFeed,
};
use ensemblr_client::{Client, ClientError};
use ensemblr_core::ProjectId;
use ensemblr_core::attachment::AttachmentKind;
use ensemblr_core::integrations::{LinearAccountId, LinearIssueId, TrackerIssue, TrackerKey};
use ensemblr_daemon::Daemon;
use ensemblr_protocol::{Failure, GhCommand, NewWorkspace, ReviewFailure, SourceRequest};
use tokio::time::timeout;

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

    add_git_setting(&fixture.root, "show_upstream_issues = true");
    client.refresh_trackers(true).await.unwrap();
    assert_eq!(
        keys(&backlog(&client).await.0),
        [github("upstream/demo", 2)]
    );

    fs::write(fixture.gh.join("default-repo"), "octocat/demo\n").unwrap();
    client.refresh_trackers(true).await.unwrap();
    assert_eq!(
        keys(&backlog(&client).await.0),
        [github("upstream/demo", 2)],
        "a clone's own default doesn't hide the parent's issues"
    );

    git(&fixture.root, &["remote", "remove", "upstream"]);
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
    add_git_setting(&fixture.root, "show_upstream_issues = true");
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

    let created = client
        .create_workspace(from_issue(project, "octocat/upstream", 7))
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
    let own = client
        .create_workspace(from_issue(project, "octocat/fork", 7))
        .await
        .unwrap();
    let seed = client.issue_seed(own.summary.id).await.unwrap();
    let [attachment] = seed.attachments.as_slice() else {
        panic!("{:?}", seed.attachments);
    };
    assert_eq!(
        attachment.path.to_string_lossy(),
        "https://github.com/octocat/fork/issues/7",
        "the fork's own issue of the same number keeps its repository"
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
    assert_eq!(left(&mut feed).await, [github("octocat/demo", 1)]);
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
    assert_eq!(joined(&mut feed).await, [github("octocat/demo", 1)]);
    drop(feed);
    drop(client);
    daemon.shutdown().await;
}

/// The chip a `#` pick attaches is a link to the issue's page.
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
        .create_workspace(from_issue(project, "octocat/demo", 1))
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

/// A new Workspace of `project` from issue `number` of `repo`.
fn from_issue(project: ProjectId, repo: &str, number: u64) -> NewWorkspace {
    new_workspace(
        project,
        SourceRequest::Issue {
            repo: Some(repo.to_owned()),
            number,
            assigned_ok: false,
            id: None,
        },
    )
}

/// Adds `setting` under a `[git]` table to `checkout`'s
/// `.ensemblr/settings.toml`.
fn add_git_setting(checkout: &Path, setting: &str) {
    let settings = checkout.join(".ensemblr/settings.toml");
    let mut text = fs::read_to_string(&settings).unwrap_or_default();
    writeln!(text, "\n[git]\n{setting}").unwrap();
    fs::write(settings, text).unwrap();
}

/// Returns the keys `feed` next says joined the Backlog.
async fn joined(feed: &mut TrackersFeed) -> Vec<TrackerKey> {
    loop {
        match timeout(PATIENCE, feed.next()).await.unwrap().unwrap() {
            TrackersEvent::Changed { upserts, .. } if !upserts.is_empty() => return keys(&upserts),
            _ => {}
        }
    }
}

/// Returns the keys `feed` next says left the Backlog.
async fn left(feed: &mut TrackersFeed) -> Vec<TrackerKey> {
    loop {
        match timeout(PATIENCE, feed.next()).await.unwrap().unwrap() {
            TrackersEvent::Changed { removed, .. } if !removed.is_empty() => return removed,
            _ => {}
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_backlog_follows_an_archive_a_restore_and_a_removed_project() {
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
    let workspace = client
        .create_workspace(from_issue(project, "octocat/demo", 1))
        .await
        .unwrap()
        .summary
        .id;
    let mut feed = client.subscribe_trackers().await.unwrap();
    assert_eq!(keys(feed.issues()), [github("octocat/demo", 2)]);

    client.archive_workspace(workspace).await.unwrap();
    assert_eq!(joined(&mut feed).await, [github("octocat/demo", 1)]);

    client.restore_workspace(workspace).await.unwrap();
    assert_eq!(left(&mut feed).await, [github("octocat/demo", 1)]);

    client.archive_workspace(workspace).await.unwrap();
    assert_eq!(joined(&mut feed).await, [github("octocat/demo", 1)]);

    fixture.issue(2, "Second");
    let second = client
        .create_workspace(from_issue(project, "octocat/demo", 2))
        .await
        .unwrap()
        .summary
        .id;
    assert_eq!(left(&mut feed).await, [github("octocat/demo", 2)]);
    client.delete_workspace(second).await.unwrap();
    assert_eq!(joined(&mut feed).await, [github("octocat/demo", 2)]);

    client.remove_project(project).await.unwrap();
    assert_eq!(left(&mut feed).await.len(), 2);
    drop(feed);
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

/// The list holds only the newest hundred issues and may be minutes old, so
/// the issue itself says whether a Workspace may be made from it.
#[tokio::test(flavor = "multi_thread")]
async fn an_open_unassigned_issue_outside_the_list_is_taken() {
    let fixture = Fixture::new();
    on_github(&fixture, &fixture.root, "origin", "octocat/demo");
    issues(&fixture, "octocat/demo", &[(1, "First")]);
    fixture.issue(101, "The hundred and first");
    let (daemon, client) = daemon(&fixture).await;
    let project = client.add_project(fixture.root.clone()).await.unwrap().id;
    client.refresh_trackers(true).await.unwrap();

    client
        .create_workspace(from_issue(project, "octocat/demo", 101))
        .await
        .unwrap();
    drop(client);
    daemon.shutdown().await;
}

/// `origin` as an SSH host alias isn't a github.com address, so the Backlog
/// asks `upstream`, and the issue it lists can be created from.
#[tokio::test(flavor = "multi_thread")]
async fn an_origin_written_as_an_instead_of_alias_still_fills_the_backlog() {
    let fixture = Fixture::new();
    git(
        &fixture.root,
        &["remote", "set-url", "origin", "gh:octocat/demo"],
    );
    git(
        &fixture.root,
        &["config", "url.https://github.com/.insteadOf", "gh:"],
    );
    issues(&fixture, "octocat/demo", &[(1, "First")]);
    let (daemon, client) = daemon(&fixture).await;
    client.add_project(fixture.root.clone()).await.unwrap();

    client.refresh_trackers(true).await.unwrap();

    assert_eq!(keys(&backlog(&client).await.0), [github("octocat/demo", 1)]);
    drop(client);
    daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn an_upstream_issue_is_taken_when_origin_is_an_ssh_alias() {
    let fixture = Fixture::new();
    let alias = "git@github-work:me/fork.git";
    git(&fixture.root, &["remote", "set-url", "origin", alias]);
    let key = format!("url.{}.insteadOf", path(&fixture.origin));
    git(&fixture.root, &["config", "--add", &key, alias]);
    on_github(&fixture, &fixture.root, "upstream", "octocat/demo");
    add_git_setting(&fixture.root, "show_upstream_issues = true");
    issues(&fixture, "octocat/demo", &[(7, "Fix upstream")]);
    fixture.issue_in("octocat/demo", 7, "Fix upstream", "body");
    let (daemon, client) = daemon(&fixture).await;
    let project = client.add_project(fixture.root.clone()).await.unwrap().id;
    client.refresh_trackers(true).await.unwrap();
    assert_eq!(keys(&backlog(&client).await.0), [github("octocat/demo", 7)]);

    client
        .create_workspace(from_issue(project, "octocat/demo", 7))
        .await
        .unwrap();
    drop(client);
    daemon.shutdown().await;
}

/// A reply with no state or no assignees says nothing of whether the issue
/// is open and unassigned, so it is a failed read.
#[tokio::test(flavor = "multi_thread")]
async fn an_issue_read_with_no_state_or_assignees_is_a_failed_read() {
    let fixture = Fixture::new();
    on_github(&fixture, &fixture.root, "origin", "octocat/demo");
    viewed(&fixture, 1, &serde_json::json!({"state": "OPEN"}));
    viewed(&fixture, 2, &serde_json::json!({"assignees": []}));
    let (daemon, client) = daemon(&fixture).await;
    let project = client.add_project(fixture.root.clone()).await.unwrap().id;

    for number in [1, 2] {
        let refused = client
            .create_workspace(from_issue(project, "octocat/demo", number))
            .await;
        assert!(
            matches!(
                refused,
                Err(ClientError::Daemon(Failure::GhFailed {
                    command: GhCommand::IssueView,
                    ..
                }))
            ),
            "{refused:?}"
        );
    }
    drop(client);
    daemon.shutdown().await;
}

/// An issue assigned or closed since the list was read is refused, though the
/// cache still holds it.
#[tokio::test(flavor = "multi_thread")]
async fn a_cached_issue_assigned_or_closed_since_is_refused() {
    let fixture = Fixture::new();
    on_github(&fixture, &fixture.root, "origin", "octocat/demo");
    issues(&fixture, "octocat/demo", &[(1, "Assigned"), (2, "Closed")]);
    viewed(
        &fixture,
        1,
        &serde_json::json!({"state": "OPEN", "assignees": [{"login": "octocat"}]}),
    );
    viewed(
        &fixture,
        2,
        &serde_json::json!({"state": "CLOSED", "assignees": []}),
    );
    let (daemon, client) = daemon(&fixture).await;
    let project = client.add_project(fixture.root.clone()).await.unwrap().id;
    client.refresh_trackers(true).await.unwrap();

    for number in [1, 2] {
        let refused = client
            .create_workspace(from_issue(project, "octocat/demo", number))
            .await;
        assert!(
            matches!(
                refused,
                Err(ClientError::Daemon(Failure::IssueNotOpen { number: of })) if of == number
            ),
            "{refused:?}"
        );
    }
    drop(client);
    daemon.shutdown().await;
}

/// Writes the fake `gh`'s view of `octocat/demo`'s issue `number`, with what
/// `standing` says of its state and assignees.
fn viewed(fixture: &Fixture, number: u64, standing: &serde_json::Value) {
    let mut json = serde_json::json!({
        "number": number,
        "title": "Seen",
        "url": format!("https://github.com/octocat/demo/issues/{number}"),
    });
    json.as_object_mut()
        .unwrap()
        .extend(standing.as_object().unwrap().clone());
    let file = fixture.gh.join(format!("issue-octocat-demo-{number}.json"));
    fs::write(file, json.to_string()).unwrap();
}

/// A fresh clone holds `origin` alone, so a committed `remote_origin` names a
/// remote it lacks. The issue another Machine listed is still read where its
/// row says it is.
#[tokio::test(flavor = "multi_thread")]
async fn a_fresh_clone_takes_an_issue_though_its_configured_remote_is_missing() {
    let fixture = Fixture::new();
    on_github(&fixture, &fixture.root, "origin", "octocat/fork");
    add_git_setting(&fixture.root, "remote_origin = 'upstream'");
    fixture.issue_in("octocat/upstream", 7, "Fix upstream", "right body");
    let (daemon, client) = daemon(&fixture).await;
    let project = client.add_project(fixture.root.clone()).await.unwrap().id;

    client
        .create_workspace(from_issue(project, "octocat/upstream", 7))
        .await
        .unwrap();
    drop(client);
    daemon.shutdown().await;
}

/// With no `main` or `master` to fall back to, a missing configured remote
/// still leaves the default branch to `origin`, which is also what gets
/// fetched: the cut holds a commit only `origin` has.
#[tokio::test(flavor = "multi_thread")]
async fn a_fresh_clone_finds_its_base_through_origin() {
    let fixture = Fixture::new();
    let root = &fixture.root;
    git(root, &["branch", "--quiet", "-m", "main", "develop"]);
    git(root, &["push", "--quiet", "origin", "develop"]);
    git(root, &["remote", "set-head", "origin", "develop"]);
    git(
        &fixture.seed,
        &["commit", "--quiet", "--allow-empty", "-m", "newer"],
    );
    git(
        &fixture.seed,
        &["push", "--quiet", "origin", "main:develop"],
    );
    let newest = git_out(&fixture.seed, &["rev-parse", "HEAD"]);
    add_git_setting(root, "remote_origin = 'upstream'");
    let (daemon, client) = daemon(&fixture).await;
    let project = client.add_project(root.clone()).await.unwrap().id;

    let summary = client
        .create_workspace(new_workspace(project, SourceRequest::DefaultBranch))
        .await
        .unwrap();

    assert_eq!(
        summary
            .summary
            .base
            .as_ref()
            .map(ensemblr_core::BaseBranch::as_str),
        Some("develop")
    );
    assert_eq!(
        git_out(&fixture.worktree(&summary.summary), &["rev-parse", "HEAD"]),
        newest
    );
    drop(client);
    daemon.shutdown().await;
}

/// A name that is neither `owner/name` nor `host/path/name` is refused.
#[tokio::test(flavor = "multi_thread")]
async fn a_repository_name_no_forge_writes_is_refused() {
    let fixture = Fixture::new();
    on_github(&fixture, &fixture.root, "origin", "octocat/demo");
    let (daemon, client) = daemon(&fixture).await;
    let project = client.add_project(fixture.root.clone()).await.unwrap().id;

    for repo in ["demo", "octocat/", "/demo", "gitlab.com//demo"] {
        let refused = client.create_workspace(from_issue(project, repo, 3)).await;
        assert!(
            matches!(
                refused,
                Err(ClientError::Daemon(Failure::InvalidRequest { ref field }))
                    if field == "source.repo"
            ),
            "{repo}: {refused:?}"
        );
    }
    drop(client);
    daemon.shutdown().await;
}

/// A lookup that fails says what the forge's CLI did, not that the request
/// was wrong.
#[tokio::test(flavor = "multi_thread")]
async fn a_lookup_that_fails_says_why() {
    let fixture = Fixture::new();
    on_github(&fixture, &fixture.root, "origin", "octocat/demo");
    fs::write(
        fixture.gh.join("issue-octocat-demo-3.fail"),
        "To get started with GitHub CLI, please run: gh auth login",
    )
    .unwrap();
    let (daemon, client) = daemon(&fixture).await;
    let project = client.add_project(fixture.root.clone()).await.unwrap().id;

    let refused = client
        .create_workspace(from_issue(project, "octocat/demo", 3))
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

/// An ssh `origin` names no port while GitLab's pages do, and its issue
/// pages read `/-/work_items/N`: a live Workspace's issue still leaves the
/// Backlog.
#[tokio::test(flavor = "multi_thread")]
async fn a_live_workspace_takes_its_gitlab_work_item_off_the_backlog() {
    let fixture = Fixture::new();
    git(
        &fixture.root,
        &[
            "remote",
            "set-url",
            "origin",
            "git@git.example.test:group/repo.git",
        ],
    );
    fs::create_dir_all(fixture.root.join(".ensemblr")).unwrap();
    fs::write(
        fixture.root.join(".ensemblr/settings.toml"),
        "[git]\nforge = \"gitlab\"\n",
    )
    .unwrap();
    fixture.gitlab_get("user", r#"{"username":"gitlab-user"}"#);
    fixture.gitlab_get(
        "projects/group%2Frepo",
        r#"{"id":7,"path_with_namespace":"group/repo","issues_enabled":true}"#,
    );
    let row = r#"[{"id":9001,"iid":3,"title":"Fix it","web_url":"https://git.example.test:8443/group/repo/-/work_items/3","state":"opened","assignees":[],"labels":[],"updated_at":"2026-12-01T00:00:00Z"}]"#;
    fixture.gitlab_get("projects/7/issues", row);
    fixture.gitlab_get("projects/group%2Frepo/issues", row);
    let (daemon, client) = daemon(&fixture).await;
    let project = client.add_project(fixture.root.clone()).await.unwrap().id;
    client.refresh_trackers(true).await.unwrap();
    assert_eq!(backlog(&client).await.0.len(), 1);

    client
        .create_workspace(from_issue(project, "git.example.test/group/repo", 3))
        .await
        .unwrap();
    assert_eq!(backlog(&client).await.0, []);
    drop(client);
    daemon.shutdown().await;

    let (daemon, client) = self::daemon(&fixture).await;
    assert_eq!(backlog(&client).await.0, [], "before any forge read");

    let renamed = row.replace("group/repo", "group/renamed");
    fixture.gitlab_get(
        "projects/group%2Frepo",
        r#"{"id":7,"path_with_namespace":"group/renamed","issues_enabled":true}"#,
    );
    fixture.gitlab_get("projects/7/issues", &renamed);
    client.refresh_trackers(true).await.unwrap();
    let (issues, freshness) = backlog(&client).await;
    assert!(
        freshness.iter().any(|source| source.source
            == TrackerSource::Gitlab {
                project,
                repo: Some("git.example.test/group/renamed".to_owned()),
            }),
        "the renamed rows are read: {freshness:?}"
    );
    assert_eq!(issues, [], "after a rename");
    drop(client);
    daemon.shutdown().await;

    let (daemon, client) = self::daemon(&fixture).await;
    assert_eq!(backlog(&client).await.0, [], "after a rename and a restart");
    drop(client);
    daemon.shutdown().await;
}

/// [`from_issue`] as the Issues view asks, which takes an assigned issue.
fn from_assigned_issue(project: ProjectId, repo: &str, number: u64) -> NewWorkspace {
    new_workspace(
        project,
        SourceRequest::Issue {
            repo: Some(repo.to_owned()),
            number,
            assigned_ok: true,
            id: None,
        },
    )
}

/// Returns why the daemon refused `answer`.
fn refusal<T>(answer: Result<T, ClientError>) -> Failure {
    match answer {
        Err(ClientError::Daemon(failure)) => failure,
        _ => panic!("the daemon refused nothing"),
    }
}

/// The Issues view may take an assigned issue, never a closed one, a pull
/// request or a reply that says nothing of its standing.
#[tokio::test(flavor = "multi_thread")]
async fn the_issues_view_takes_an_assigned_issue_but_never_a_closed_one() {
    let fixture = Fixture::new();
    on_github(&fixture, &fixture.root, "origin", "octocat/demo");
    let assigned = serde_json::json!([{"login": "hubot"}]);
    viewed(
        &fixture,
        1,
        &serde_json::json!({"state": "OPEN", "assignees": assigned}),
    );
    viewed(
        &fixture,
        2,
        &serde_json::json!({"state": "CLOSED", "assignees": []}),
    );
    viewed(
        &fixture,
        3,
        &serde_json::json!({"state": "OPEN", "assignees": [],
            "url": "https://github.com/octocat/demo/pull/3"}),
    );
    viewed(&fixture, 4, &serde_json::json!({"state": "OPEN"}));
    let (daemon, client) = daemon(&fixture).await;
    let project = client.add_project(fixture.root.clone()).await.unwrap().id;
    let without = client
        .create_workspace(from_issue(project, "octocat/demo", 1))
        .await;
    assert_eq!(refusal(without), Failure::IssueNotOpen { number: 1 });
    let closed = client
        .create_workspace(from_assigned_issue(project, "octocat/demo", 2))
        .await;
    assert_eq!(refusal(closed), Failure::IssueNotOpen { number: 2 });
    let request = client
        .create_workspace(from_assigned_issue(project, "octocat/demo", 3))
        .await;
    assert_eq!(refusal(request), Failure::IssueNotFound { number: 3 });
    let unsaid = client
        .create_workspace(from_assigned_issue(project, "octocat/demo", 4))
        .await;
    assert!(matches!(refusal(unsaid), Failure::GhFailed { .. }));
    client
        .create_workspace(from_assigned_issue(project, "octocat/demo", 1))
        .await
        .unwrap();
    drop(client);
    daemon.shutdown().await;
}
