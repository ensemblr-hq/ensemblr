//! GitHub and GitLab issues in the Issues view through the socket (ADR 0313):
//! one list per repository however many Projects read it, its failures its
//! own, only repositories of this daemon's Projects acted on, and nothing of
//! it in the Backlog. The fake `gh` and `glab` stand in for the forges;
//! nothing reaches the network.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use std::fs;
use std::io::Write as _;
use std::path::PathBuf;
use std::process::Command;

use ensemblr_client::integrations::{
    ForgeIssueField, ForgeIssueList, ForgeIssueOutcome, ForgeIssuePatch, ForgeIssueRefusal,
    ForgeIssueRights, IntegrationsFailure, SourceFreshness, SourceProblem, TrackerSource,
    TrackersEvent,
};
use ensemblr_client::{Client, ClientError};
use ensemblr_core::ProjectId;
use ensemblr_core::forge::Forge;
use ensemblr_core::integrations::{IssueContainer, IssueState, TrackerKey};
use ensemblr_daemon::Daemon;
use ensemblr_protocol::{AssigneeTick, BlobPlace, Edit, Failure};
use serde_json::{Value, json};

use crate::support::{Fixture, PATIENCE, git, path};

/// A daemon on `fixture`, its GitHub user `mona` and GitLab user `tanuki`,
/// and a client of it through the socket.
async fn daemon(fixture: &Fixture) -> (Daemon, Client) {
    fs::write(fixture.gh.join("login"), "mona\n").unwrap();
    fixture.gitlab_get("user", r#"{"id":7,"username":"tanuki"}"#);
    let daemon = Daemon::start(fixture.config()).await.unwrap();
    let client = Client::connect(daemon.socket(), "forge issue tests")
        .await
        .unwrap();
    (daemon, client)
}

/// Another clone of the fixture's origin, under `src/<name>`, whose `origin`
/// reads as `url` while git still fetches from the fixture.
fn clone(fixture: &Fixture, name: &str, url: &str) -> PathBuf {
    let dest = fixture.temp.path().join("src").join(name);
    git(
        fixture.temp.path(),
        &["clone", "--quiet", path(&fixture.origin), path(&dest)],
    );
    git(&dest, &["remote", "set-url", "origin", url]);
    let key = format!("url.{}.insteadOf", path(&fixture.origin));
    git(&dest, &["config", "--add", &key, url]);
    dest
}

/// A row as `gh issue list --json` gives it, updated on day `day`.
fn row(slug: &str, number: u64, title: &str, assignees: &[&str], day: u8) -> Value {
    let assignees: Vec<Value> = assignees
        .iter()
        .map(|login| json!({"login": login, "name": ""}))
        .collect();
    json!({
        "number": number,
        "id": format!("I_{}_{number}", slug.replace('/', "_")),
        "title": title,
        "url": format!("https://github.com/{slug}/issues/{number}"),
        "updatedAt": format!("2026-12-{day:02}T10:00:00Z"),
        "assignees": assignees,
    })
}

/// What the fake `gh` lists for `slug`.
fn listed(fixture: &Fixture, slug: &str, rows: &[Value]) {
    let file = fixture
        .gh
        .join(format!("issues-{}.json", slug.replace('/', "-")));
    fs::write(file, Value::from(rows.to_vec()).to_string()).unwrap();
}

/// An issue of `group/proj` as GitLab's REST API gives it.
fn gitlab_row(iid: u64, title: &str, kind: &str, state: &str, day: u8) -> Value {
    json!({
        "id": 900 + iid,
        "iid": iid,
        "project_id": 5,
        "title": title,
        "web_url": format!("https://gitlab.com/group/proj/-/work_items/{iid}"),
        "updated_at": format!("2026-12-{day:02}T11:00:00.000Z"),
        "state": state,
        "issue_type": kind,
        "assignees": [{"id": 7, "username": "tanuki", "name": "Tanuki"}],
    })
}

/// The container id and number of every row, in the list's order.
fn numbers(list: &ForgeIssueList) -> Vec<(String, u64)> {
    list.rows
        .iter()
        .map(|row| {
            let number = row.issue.identifier.trim_start_matches('#').parse();
            let container = row.issue.container.clone().unwrap();
            (container.id, number.unwrap())
        })
        .collect()
}

/// The source of `project` in `sources`.
fn source_of(sources: &[SourceFreshness], project: ProjectId) -> &SourceFreshness {
    sources
        .iter()
        .find(|source| {
            matches!(
                &source.source,
                TrackerSource::Github { project: of, .. }
                    | TrackerSource::Gitlab { project: of, .. } if *of == project
            )
        })
        .unwrap()
}

/// The calls the fake of `forge` got whose arguments hold `words`.
fn calls(fixture: &Fixture, forge: Forge, words: &str) -> Vec<String> {
    let state = match forge {
        Forge::Github => &fixture.gh,
        Forge::Gitlab => &fixture.glab,
    };
    fs::read_to_string(state.join("log"))
        .unwrap_or_default()
        .lines()
        .filter(|line| line.contains(words))
        .map(str::to_owned)
        .collect()
}

/// How many of the view's own `gh issue list` calls the fake got.
fn view_lists(fixture: &Fixture) -> usize {
    calls(fixture, Forge::Github, "sort:updated-desc --limit")
        .iter()
        .filter(|line| !line.contains("no:assignee"))
        .count()
}

/// The container of the takers request, which a forge key doesn't need.
fn no_container() -> IssueContainer {
    IssueContainer {
        id: String::new(),
        key: String::new(),
        name: String::new(),
    }
}

/// The key of GitHub issue `number` of `repo`.
fn github(repo: &str, number: u64) -> TrackerKey {
    TrackerKey::Github {
        repo: repo.to_owned(),
        number,
    }
}

/// Whether `result` refused the request as being about no repository here.
fn unknown<T: std::fmt::Debug>(result: Result<T, ClientError>) -> bool {
    matches!(
        result,
        Err(ClientError::Daemon(Failure::Integrations(
            IntegrationsFailure::ForgeIssue {
                refusal: ForgeIssueRefusal::UnknownRepository
            }
        )))
    )
}

#[tokio::test(flavor = "multi_thread")]
async fn each_repository_is_listed_once_with_every_project_that_reads_it() {
    let fixture = Fixture::new();
    let second = clone(&fixture, "second", "https://github.com/octocat/demo.git");
    let other = clone(&fixture, "other", "https://github.com/octocat/other.git");
    let lab = clone(&fixture, "lab", "https://gitlab.com/group/proj.git");
    let demo_rows = [
        row("octocat/demo", 42, "Demo's", &["hubot", "mona"], 3),
        row("octocat/demo", 1, "Nobody's", &[], 1),
    ];
    listed(&fixture, "octocat/demo", &demo_rows);
    let others = [row("octocat/other", 42, "Other's", &["hubot"], 4)];
    listed(&fixture, "octocat/other", &others);
    let (daemon, client) = daemon(&fixture).await;
    fixture.gitlab_get(
        "projects/group%2Fproj/issues",
        &json!([gitlab_row(42, "Lab's", "issue", "opened", 2)]).to_string(),
    );
    let demo = client.add_project(fixture.root.clone()).await.unwrap().id;
    let second = client.add_project(second).await.unwrap().id;
    let other = client.add_project(other).await.unwrap().id;
    let lab = client.add_project(lab).await.unwrap().id;

    let list = client.forge_issues(false).await.unwrap();

    assert_eq!(
        numbers(&list),
        [
            ("github.com/octocat/other".to_owned(), 42),
            ("github.com/octocat/demo".to_owned(), 42),
            ("gitlab.com/group/proj".to_owned(), 42),
            ("github.com/octocat/demo".to_owned(), 1),
        ]
    );
    let mine = &list.rows[1].issue;
    assert_eq!(mine.key, github("octocat/demo", 42));
    assert_eq!(mine.viewer.as_deref(), Some("mona"));
    assert_eq!(mine.assignee.as_ref().unwrap().id, "mona");
    assert_eq!(mine.state, IssueState::Open);
    assert_eq!(mine.account, None);
    let mut both = vec![demo, second];
    both.sort();
    assert_eq!(mine.takers, both);
    assert_eq!(list.rows[0].issue.assignee.as_ref().unwrap().id, "hubot");
    assert_eq!(list.rows[0].issue.takers, [other]);
    assert_eq!(list.rows[0].id.as_deref(), Some("I_octocat_other_42"));
    assert_eq!(list.rows[2].issue.takers, [lab]);
    assert_eq!(list.rows[2].id.as_deref(), Some("942"));
    assert_eq!(list.repositories.len(), 3);
    assert_eq!(list.sources.len(), 4);
    assert!(list.sources.iter().all(|source| source.failure.is_none()));
    assert!(list.cut.is_empty());
    let takers = client.issue_takers(github("Octocat/Demo", 42), no_container());
    assert_eq!(takers.await.unwrap(), both);

    let asked = view_lists(&fixture);
    assert_eq!(asked, 2, "one list per GitHub repository");
    client.forge_issues(false).await.unwrap();
    assert_eq!(view_lists(&fixture), asked, "kept for five minutes");
    client.forge_issues(true).await.unwrap();
    assert_eq!(view_lists(&fixture), asked + 2);

    client.refresh_trackers(true).await.unwrap();
    let backlog = client.subscribe_trackers().await.unwrap();
    let keys: Vec<_> = backlog.issues().iter().map(|issue| &issue.key).collect();
    assert!(keys.contains(&&github("octocat/demo", 1)));
    assert!(!keys.contains(&&github("octocat/demo", 42)));
    daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_failing_repository_keeps_its_rows_and_hides_no_other() {
    let fixture = Fixture::new();
    let broken = clone(&fixture, "broken", "https://github.com/octocat/broken.git");
    let quiet = clone(&fixture, "quiet", "https://github.com/octocat/quiet.git");
    listed(
        &fixture,
        "octocat/demo",
        &[row("octocat/demo", 1, "Fine", &[], 2)],
    );
    listed(
        &fixture,
        "octocat/broken",
        &[row("octocat/broken", 7, "Kept", &[], 1)],
    );
    fs::write(fixture.gh.join("disabled"), "octocat/quiet\n").unwrap();
    let (daemon, client) = daemon(&fixture).await;
    let demo = client.add_project(fixture.root.clone()).await.unwrap().id;
    let broken = client.add_project(broken).await.unwrap().id;
    let quiet = client.add_project(quiet).await.unwrap().id;
    let first = client.forge_issues(false).await.unwrap();
    assert_eq!(first.rows.len(), 2);
    assert_eq!(source_of(&first.sources, quiet).failure, None);
    assert_eq!(first.repositories.len(), 3);

    fs::write(
        fixture.gh.join("issues-octocat-broken.fail"),
        "GraphQL: something broke\n",
    )
    .unwrap();
    let after = client.forge_issues(true).await.unwrap();
    assert_eq!(after.rows.len(), 2, "the last rows stay");
    let failed = source_of(&after.sources, broken);
    assert_eq!(failed.failure, Some(SourceProblem::GhFailed));
    assert!(failed.failure_since.is_some());
    assert_eq!(source_of(&after.sources, demo).failure, None);

    let listed_before = view_lists(&fixture);
    fs::write(fixture.gh.join("login"), "hubot\n").unwrap();
    let other_user = client.forge_issues(false).await.unwrap();
    assert!(view_lists(&fixture) > listed_before, "another user reads anew");
    assert_eq!(other_user.rows.len(), 1, "no row of the last user is kept");
    assert_eq!(other_user.rows[0].issue.viewer.as_deref(), Some("hubot"));

    fs::write(
        fixture.gh.join("login.fail"),
        "To get started with GitHub CLI, please run:  gh auth login\n",
    )
    .unwrap();
    let signed_out = client.forge_issues(false).await.unwrap();
    assert!(signed_out.rows.is_empty());
    assert_eq!(
        source_of(&signed_out.sources, demo).failure,
        Some(SourceProblem::GhNotAuthenticated)
    );

    fs::remove_file(fixture.gh.join("login.fail")).unwrap();
    assert!(!client.forge_issues(false).await.unwrap().rows.is_empty());
    fs::remove_file(fixture.temp.path().join("bin/gh")).unwrap();
    let missing = client.forge_issues(false).await.unwrap();
    assert!(missing.rows.is_empty());
    assert_eq!(
        source_of(&missing.sources, demo).failure,
        Some(SourceProblem::GhMissing)
    );
    daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_renamed_repository_keeps_working_until_another_takes_its_name() {
    let fixture = Fixture::new();
    listed(
        &fixture,
        "octocat/demo",
        &[row("octocat/renamed", 1, "Moved", &[], 1)],
    );
    let (daemon, client) = daemon(&fixture).await;
    let demo = client.add_project(fixture.root.clone()).await.unwrap().id;

    let list = client.forge_issues(false).await.unwrap();

    let moved = &list.rows[0].issue;
    assert_eq!(moved.url, "https://github.com/octocat/renamed/issues/1");
    assert_eq!(moved.container.as_ref().unwrap().id, "github.com/octocat/demo");
    assert_eq!(moved.takers, [demo]);
    let takers = client.issue_takers(github("octocat/renamed", 1), no_container());
    assert_eq!(takers.await.unwrap(), [demo]);

    let new = clone(&fixture, "new", "https://github.com/octocat/renamed.git");
    listed(
        &fixture,
        "octocat/renamed",
        &[row("octocat/renamed", 2, "New one", &[], 2)],
    );
    let new = client.add_project(new).await.unwrap().id;
    let both = client.forge_issues(false).await.unwrap();
    assert_eq!(both.repositories.len(), 2);
    let takers = client.issue_takers(github("octocat/renamed", 1), no_container());
    assert_eq!(takers.await.unwrap(), [new], "a name's own repository wins");

    client.remove_project(new).await.unwrap();
    let after = client.forge_issues(false).await.unwrap();
    assert_eq!(numbers(&after), [("github.com/octocat/demo".to_owned(), 1)]);
    daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn an_address_outside_the_projects_is_refused() {
    let fixture = Fixture::new();
    let (daemon, client) = daemon(&fixture).await;
    client.add_project(fixture.root.clone()).await.unwrap();

    for url in [
        "https://github.com/octocat/elsewhere/issues/1",
        "https://evil.test/octocat/demo/issues/1",
        "https://github.com.evil.test/octocat/demo/issues/1",
        "https://user@github.com/octocat/demo/issues/1",
        "https://github.com:443/octocat/demo/issues/1",
        "http://github.com/octocat/demo/issues/1",
        "https://github.com/octocat/demo/issues/1/../2",
        "https://github.com/octocat/other/../demo/issues/1",
        "https://github.com/octocat%2Fdemo/issues/1",
        "https://github.com/octocat/demo%2F..%2Fother/issues/1",
        "https://github.com/octocat/demo/issues/1?x=1",
        "https://github.com/octocat/demo/issues/01",
        "https://github.com/octocat/demo/pull/1",
    ] {
        assert!(unknown(client.forge_issue(url).await), "{url}");
        let update = client.update_forge_issue(url, None, Default::default());
        assert!(unknown(update.await), "{url}");
    }
    assert!(calls(&fixture, Forge::Github, "graphql").is_empty());
    daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn search_covers_every_state_and_keeps_what_one_source_found() {
    let fixture = Fixture::new();
    let lab = clone(&fixture, "lab", "https://gitlab.com/group/proj.git");
    let found = |number: u64, state: &str, reason: Value| {
        json!({
            "number": number,
            "node_id": format!("I_{number}"),
            "title": format!("Retry {number}"),
            "html_url": format!("https://github.com/octocat/demo/issues/{number}"),
            "updated_at": format!("2026-12-0{number}T10:00:00Z"),
            "state": state,
            "state_reason": reason,
            "assignees": [],
        })
    };
    let mut pull = found(3, "open", Value::Null);
    pull["pull_request"] = json!({});
    let answer = json!({
        "total_count": 3,
        "items": [
            found(1, "closed", json!("completed")),
            found(2, "closed", json!("not_planned")),
            pull,
        ],
    });
    let (daemon, client) = daemon(&fixture).await;
    fixture.write_api(
        Forge::Github,
        "GET",
        "search/issues",
        200,
        None,
        &answer.to_string(),
    );
    let hits = json!([
        gitlab_row(4, "Retry task", "task", "opened", 4),
        gitlab_row(5, "Retry closed", "issue", "closed", 5),
    ]);
    fixture.gitlab_get("projects/group%2Fproj/issues", &hits.to_string());
    let demo = client.add_project(fixture.root.clone()).await.unwrap().id;
    let lab = client.add_project(lab).await.unwrap().id;

    let search = client.search_forge_issues("retry repo:x/y \"", None, None);
    let list = search.await.unwrap();

    let states: Vec<_> = list
        .rows
        .iter()
        .map(|row| (row.issue.identifier.as_str(), row.issue.state))
        .collect();
    assert_eq!(
        states,
        [
            ("#5", IssueState::Completed),
            ("#2", IssueState::Canceled),
            ("#1", IssueState::Completed),
        ]
    );
    let asked = calls(&fixture, Forge::Github, "search/issues");
    assert!(asked[0].contains("%22retry%22+%22repo%3Ax%2Fy%22+repo%3Aoctocat%2Fdemo+is%3Aissue"));
    let asked = calls(&fixture, Forge::Gitlab, "search=");
    assert!(asked[0].contains("search=retry+repo%3Ax%2Fy+%22"), "{asked:?}");

    fixture.write_api(Forge::Github, "GET", "search/issues", 500, None, "{}");
    let part = client.search_forge_issues("retry", None, None).await.unwrap();
    assert_eq!(part.rows.len(), 1, "GitLab's hits stay");
    assert_eq!(
        source_of(&part.sources, demo).failure,
        Some(SourceProblem::GhFailed)
    );
    assert_eq!(source_of(&part.sources, lab).failure, None);

    let repository = Some("gitlab.com/group/proj".to_owned());
    let narrowed = client.search_forge_issues("retry", None, repository);
    assert_eq!(narrowed.await.unwrap().sources.len(), 1);
    let github_only = client.search_forge_issues("retry", Some(Forge::Github), None);
    assert!(github_only.await.unwrap().rows.is_empty());
    daemon.shutdown().await;
}

/// The answer of the detail query for issue `number` of `octocat/demo`,
/// written where the fake `gh` reads it.
fn graphql(fixture: &Fixture, name: &str, answer: &Value) {
    let dir = fixture.gh.join("api/POST");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join(format!("graphql_{name}.json")), answer.to_string()).unwrap();
}

/// A comment as the detail query gives it.
fn comment(id: &str, author: Value) -> Value {
    json!({"id": id, "body": id, "createdAt": "2026-12-01T10:00:00Z", "author": author})
}

/// GitHub issue `number` of `octocat/demo` as the detail query gives it, with
/// `body`, assigned to `assignees`, updated on day `day`.
fn github_issue(number: u64, body: &str, assignees: &[&str], day: u8) -> Value {
    let nodes: Vec<Value> = assignees
        .iter()
        .map(|login| json!({"login": login, "name": ""}))
        .collect();
    json!({"data": {
        "viewer": {"login": "mona"},
        "repository": {
            "isArchived": false,
            "assignableUsers": {"nodes": [{"login": "hubot", "name": "Hubot"}]},
            "issueOrPullRequest": {
                "__typename": "Issue",
                "id": format!("I_{number}"),
                "number": number,
                "title": "Retry uploads",
                "url": format!("https://github.com/octocat/demo/issues/{number}"),
                "state": "OPEN",
                "stateReason": null,
                "body": body,
                "updatedAt": format!("2026-12-{day:02}T10:00:00Z"),
                "viewerCanUpdate": true,
                "viewerCanClose": true,
                "viewerCanReopen": false,
                "viewerCanAssign": true,
                "labels": {"nodes": [{"id": "L1", "name": "bug"}]},
                "assignees": {"totalCount": nodes.len(), "nodes": nodes},
                "comments": {
                    "pageInfo": {"hasNextPage": false, "endCursor": null},
                    "nodes": [],
                },
            },
        },
    }})
}

/// Whether `result` was refused as `wanted`.
fn refused<T: std::fmt::Debug>(result: Result<T, ClientError>, wanted: &ForgeIssueRefusal) -> bool {
    matches!(
        result,
        Err(ClientError::Daemon(Failure::Integrations(
            IntegrationsFailure::ForgeIssue { refusal }
        ))) if refusal == *wanted
    )
}

/// The page of issue `number` of `octocat/demo`.
fn page(number: u64) -> String {
    format!("https://github.com/octocat/demo/issues/{number}")
}

#[tokio::test(flavor = "multi_thread")]
async fn a_github_issue_in_full_has_every_comment_and_what_may_change() {
    let fixture = Fixture::new();
    let (daemon, client) = daemon(&fixture).await;
    let demo = client.add_project(fixture.root.clone()).await.unwrap().id;
    let mut first = github_issue(42, "Text", &["mona"], 3);
    first["data"]["repository"]["issueOrPullRequest"]["comments"] = json!({
        "pageInfo": {"hasNextPage": true, "endCursor": "c1"},
        "nodes": [comment("C1", json!({"login": "hubot"}))],
    });
    let mut second = first.clone();
    second["data"]["repository"]["issueOrPullRequest"]["comments"] = json!({
        "pageInfo": {"hasNextPage": false, "endCursor": null},
        "nodes": [comment("C2", Value::Null)],
    });
    graphql(&fixture, "octocat_demo_42", &first);
    graphql(&fixture, "octocat_demo_42_c1", &second);
    let pull = json!({"data": {"viewer": {"login": "mona"}, "repository": {
        "isArchived": false,
        "assignableUsers": {"nodes": []},
        "issueOrPullRequest": {"__typename": "PullRequest"},
    }}});
    graphql(&fixture, "octocat_demo_1", &pull);
    let gone = json!({
        "data": {"viewer": {"login": "mona"}, "repository": null},
        "errors": [{"type": "NOT_FOUND", "message": "no"}],
    });
    graphql(&fixture, "octocat_demo_9", &gone);

    let full = client.forge_issue(&page(42)).await.unwrap();

    assert_eq!(full.row.issue, full.detail.issue);
    assert_eq!(full.row.id.as_deref(), Some("I_42"));
    assert_eq!(full.row.issue.takers, [demo]);
    assert_eq!(full.detail.description.as_deref(), Some("Text"));
    let comments: Vec<_> = full
        .detail
        .comments
        .iter()
        .map(|c| (c.body.as_str(), c.author.as_deref()))
        .collect();
    assert_eq!(comments, [("C1", Some("hubot")), ("C2", None)]);
    assert!(!full.detail.comments_incomplete);
    assert_eq!(full.detail.labels[0].name, "bug");
    let assignable: Vec<_> = full.assignable.iter().map(|p| p.id.as_str()).collect();
    assert_eq!(assignable, ["hubot", "mona"]);
    assert_eq!(
        full.may,
        ForgeIssueRights {
            text: true,
            state: true,
            assignees: true
        }
    );
    assert!(refused(
        client.forge_issue(&page(1)).await,
        &ForgeIssueRefusal::NotAnIssue
    ));
    assert!(refused(
        client.forge_issue(&page(9)).await,
        &ForgeIssueRefusal::NotFound
    ));
    let asked = fs::read_to_string(fixture.gh.join("stdin.log")).unwrap();
    assert!(asked.contains("\"number\":42"), "variables, not text: {asked}");
    daemon.shutdown().await;
}

/// The fake `glab`'s answers for issue `group/proj#42`, its notes in two
/// pages of which the first is short.
fn gitlab_issue_42(fixture: &Fixture, kind: &str) {
    let mut issue = gitlab_row(42, "Retry uploads", kind, "opened", 3);
    issue["description"] = json!("Text");
    issue["author"] = json!({"id": 9, "username": "author"});
    issue["assignees"] = json!([{"id": 9, "username": "author", "name": "An Author"}]);
    issue["labels"] = json!(["bug"]);
    issue["due_date"] = json!("2027-01-31");
    fixture.gitlab_get("projects/group%2Fproj/issues/42", &issue.to_string());
    fixture.gitlab_get("projects/5", r#"{"id":5,"archived":false}"#);
    let note = |id: u64| {
        json!({
            "id": id,
            "body": id.to_string(),
            "created_at": "2026-12-01T10:00:00Z",
            "author": {"username": "author"},
            "system": false,
        })
    };
    let notes = "projects/5/issues/42/notes";
    fixture.gitlab_get(notes, &json!([note(1)]).to_string());
    let answer = fixture.api_answer(Forge::Gitlab, "GET", notes);
    fs::write(format!("{}.headers", answer.display()), "X-Next-Page: 2\n").unwrap();
    fs::write(
        format!("{}.page2.json", answer.display()),
        json!([note(2)]).to_string(),
    )
    .unwrap();
    fixture.gitlab_get(
        "projects/5/members/all",
        r#"[{"id":8,"username":"other","name":"Other","access_level":30}]"#,
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_gitlab_issue_follows_the_next_page_and_reads_the_user_s_level() {
    let fixture = Fixture::new();
    let lab = clone(&fixture, "lab", "https://gitlab.com/group/proj.git");
    let (daemon, client) = daemon(&fixture).await;
    client.add_project(lab).await.unwrap();
    gitlab_issue_42(&fixture, "issue");
    fixture.gitlab_get("projects/5/members/all/7", r#"{"access_level":20}"#);
    let url = "https://gitlab.com/group/proj/-/work_items/42";

    let full = client.forge_issue(url).await.unwrap();

    assert_eq!(full.row.id.as_deref(), Some("942"));
    assert_eq!(full.detail.description.as_deref(), Some("Text"));
    assert_eq!(full.detail.due_date.as_deref(), Some("2027-01-31"));
    assert_eq!(full.detail.comments.len(), 2);
    assert!(!full.detail.comments_incomplete);
    assert_eq!(full.assignees[0].name, "An Author");
    let assignable: Vec<_> = full.assignable.iter().map(|p| p.id.as_str()).collect();
    assert_eq!(assignable, ["other", "tanuki", "author"]);
    assert!(full.may.text && full.may.state && full.may.assignees);

    fixture.gitlab_drop("projects/5/members/all/7");
    let outsider = client.forge_issue(url).await.unwrap();
    assert_eq!(outsider.may, ForgeIssueRights::default());

    gitlab_issue_42(&fixture, "task");
    assert!(refused(
        client.forge_issue(url).await,
        &ForgeIssueRefusal::NotAnIssue
    ));
    daemon.shutdown().await;
}

/// A PNG's first bytes and some more.
const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0picture";

#[tokio::test(flavor = "multi_thread")]
async fn a_picture_is_fetched_only_from_the_issue_s_own_forge() {
    let fixture = Fixture::new();
    let lab = clone(&fixture, "lab", "https://gitlab.com/group/proj.git");
    let (daemon, client) = daemon(&fixture).await;
    client.add_project(fixture.root.clone()).await.unwrap();
    client.add_project(lab).await.unwrap();
    let uuid = "1b4e28ba-2fa1-11d2-883f-0016d3cca427";
    let text = "1b4e28ba-2fa1-11d2-883f-0016d3cca428";
    let huge = "1b4e28ba-2fa1-11d2-883f-0016d3cca429";
    fs::create_dir_all(fixture.gh.join("assets")).unwrap();
    fs::write(fixture.gh.join("assets").join(uuid), PNG).unwrap();
    fs::write(fixture.gh.join("assets").join(text), "<svg>").unwrap();
    let mut big = PNG.to_vec();
    big.resize(20 * 1024 * 1024 + 1, 0);
    fs::write(fixture.gh.join("assets").join(huge), big).unwrap();
    let asset = |uuid: &str| BlobPlace::ForgeAsset {
        url: page(42),
        address: format!("https://github.com/user-attachments/assets/{uuid}"),
    };

    let (stat, bytes) = client.read_blob_all(asset(uuid)).await.unwrap();

    assert_eq!(bytes, PNG);
    assert_eq!(stat.media_type.as_deref(), Some("image/png"));
    let asked = calls(&fixture, Forge::Github, "user-attachments").len();
    assert_eq!(asked, 1, "kept after the first fetch");
    assert!(client.stat_blob(asset(text)).await.is_err(), "not a picture");
    assert!(client.stat_blob(asset(huge)).await.is_err(), "too large");

    let secret = "0123456789abcdef0123456789abcdef";
    let upload = fixture.api_answer(
        Forge::Gitlab,
        "GET",
        &format!("projects/group%2Fproj/uploads/{secret}/shot.png"),
    );
    fs::create_dir_all(upload.parent().unwrap()).unwrap();
    fs::write(format!("{}.bin", upload.display()), PNG).unwrap();
    let lab_page = "https://gitlab.com/group/proj/-/work_items/42";
    let place = |url: &str, address: String| BlobPlace::ForgeAsset {
        url: url.to_owned(),
        address,
    };
    let fine = place(lab_page, format!("/uploads/{secret}/shot.png"));
    assert_eq!(client.read_blob_all(fine).await.unwrap().1, PNG);

    let before = (
        calls(&fixture, Forge::Github, "api https").len(),
        calls(&fixture, Forge::Gitlab, "uploads").len(),
    );
    let refused = [
        place(&page(42), format!("https://evil.test/user-attachments/assets/{uuid}")),
        place(&page(42), format!("http://github.com/user-attachments/assets/{uuid}")),
        place(&page(42), "https://github.com/user-attachments/assets/x".to_owned()),
        place(&page(42), format!("https://github.com/user-attachments/assets/{uuid}?a=1")),
        place(&page(42), format!("https://github.com/user-attachments/assets/{uuid}/../x")),
        place(&page(42), "https://github.com/user-attachments/files/1/a.txt".to_owned()),
        place(&page(42), format!("/uploads/{secret}/shot.png")),
        place(lab_page, "/uploads/nothex/shot.png".to_owned()),
        place(lab_page, format!("/uploads/{secret}/..")),
        place(lab_page, format!("/uploads/{secret}/a/shot.png")),
        place(lab_page, format!("/uploads/{secret}/%2e%2e")),
        place(lab_page, format!("/uploads/{secret}/shot.png?x=1")),
        place(lab_page, format!("//evil.test/uploads/{secret}/shot.png")),
        place(lab_page, format!("https://gitlab.com/uploads/{secret}/shot.png")),
        place("https://gitlab.com/group/other/-/issues/1", format!("/uploads/{secret}/shot.png")),
    ];
    for place in refused {
        assert!(client.stat_blob(place.clone()).await.is_err(), "{place:?}");
    }
    let after = (
        calls(&fixture, Forge::Github, "api https").len(),
        calls(&fixture, Forge::Gitlab, "uploads").len(),
    );
    assert_eq!(after, before, "nothing refused reaches a CLI");
    daemon.shutdown().await;
}

/// What the fake `gh` answers a write of issue `number` with.
fn patched(fixture: &Fixture, number: u64, title: &str, body: &str, state: &str, who: &[&str]) {
    let assignees: Vec<Value> = who.iter().map(|login| json!({"login": login})).collect();
    let answer = json!({
        "number": number,
        "node_id": format!("I_{number}"),
        "title": title,
        "body": body,
        "html_url": page(number),
        "updated_at": "2026-12-28T10:00:00Z",
        "state": state,
        "state_reason": if state == "closed" { json!("completed") } else { Value::Null },
        "assignees": assignees,
    });
    let path = format!("repos/octocat/demo/issues/{number}");
    fixture.write_api(Forge::Github, "PATCH", &path, 200, None, &answer.to_string());
}

/// An edit of the title from `from` to `to`.
fn retitled(from: &str, to: &str) -> ForgeIssuePatch {
    ForgeIssuePatch {
        title: Some(Edit {
            from: from.to_owned(),
            to: to.to_owned(),
        }),
        ..ForgeIssuePatch::default()
    }
}

/// An edit giving `id` the issue or taking them off it.
fn tick(id: &str, assigned: bool) -> ForgeIssuePatch {
    ForgeIssuePatch {
        assignee: Some(AssigneeTick {
            id: id.to_owned(),
            assigned,
        }),
        ..ForgeIssuePatch::default()
    }
}

/// What the fake of `forge` got on standard input, a line for each call.
fn sent(fixture: &Fixture, forge: Forge) -> Vec<Value> {
    let state = match forge {
        Forge::Github => &fixture.gh,
        Forge::Gitlab => &fixture.glab,
    };
    fs::read_to_string(state.join("stdin.log"))
        .unwrap_or_default()
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .filter(|body| body.get("query").is_none())
        .collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_save_sends_the_text_on_standard_input_and_shows_at_once() {
    let fixture = Fixture::new();
    listed(
        &fixture,
        "octocat/demo",
        &[row("octocat/demo", 42, "Retry uploads", &["mona"], 3)],
    );
    let (daemon, client) = daemon(&fixture).await;
    client.add_project(fixture.root.clone()).await.unwrap();
    client.forge_issues(false).await.unwrap();
    graphql(&fixture, "octocat_demo_42", &github_issue(42, "Text", &["mona"], 3));
    let long = "A long line of text. ".repeat(3000);
    patched(&fixture, 42, "Retry all uploads", &long, "open", &["mona"]);
    let mut patch = retitled("Retry uploads", "Retry all uploads");
    patch.description = Some(Edit {
        from: "Text".to_owned(),
        to: long.clone(),
    });

    let saved = client
        .update_forge_issue(&page(42), Some("I_42".to_owned()), patch)
        .await
        .unwrap();

    assert_eq!(saved.outcome, ForgeIssueOutcome::Saved);
    assert_eq!(saved.detail.row.issue.title, "Retry all uploads");
    assert_eq!(saved.detail.detail.description.as_deref(), Some(long.as_str()));
    assert_eq!(
        sent(&fixture, Forge::Github),
        [json!({"title": "Retry all uploads", "body": long})]
    );
    let log = fs::read_to_string(fixture.gh.join("log")).unwrap();
    assert!(!log.contains("A long line"), "no text in the arguments");
    let lists = view_lists(&fixture);
    let kept = client.forge_issues(false).await.unwrap();
    assert_eq!(kept.rows[0].issue.title, "Retry all uploads");
    assert_eq!(view_lists(&fixture), lists);
    daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_closed_issue_leaves_the_list_and_the_backlog() {
    let fixture = Fixture::new();
    listed(
        &fixture,
        "octocat/demo",
        &[row("octocat/demo", 7, "Nobody's", &[], 3)],
    );
    let (daemon, client) = daemon(&fixture).await;
    client.add_project(fixture.root.clone()).await.unwrap();
    client.forge_issues(false).await.unwrap();
    client.refresh_trackers(true).await.unwrap();
    let mut backlog = client.subscribe_trackers().await.unwrap();
    let key = github("octocat/demo", 7);
    assert!(backlog.issues().iter().any(|issue| issue.key == key));
    graphql(&fixture, "octocat_demo_7", &github_issue(7, "Text", &[], 3));
    patched(&fixture, 7, "Retry uploads", "Text", "closed", &[]);
    let asked = calls(&fixture, Forge::Github, "no:assignee").len();
    let close = ForgeIssuePatch {
        open: Some(false),
        ..ForgeIssuePatch::default()
    };

    let saved = client
        .update_forge_issue(&page(7), Some("I_7".to_owned()), close)
        .await
        .unwrap();

    assert_eq!(saved.outcome, ForgeIssueOutcome::Saved);
    assert_eq!(saved.detail.row.issue.state, IssueState::Completed);
    assert_eq!(
        sent(&fixture, Forge::Github),
        [json!({"state": "closed", "state_reason": "completed"})]
    );
    assert!(client.forge_issues(false).await.unwrap().rows.is_empty());
    loop {
        let event = tokio::time::timeout(PATIENCE, backlog.next()).await;
        match event.unwrap().unwrap() {
            TrackersEvent::Changed { removed, .. } if removed.contains(&key) => break,
            _ => {}
        }
    }
    assert!(calls(&fixture, Forge::Github, "no:assignee").len() > asked);
    daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn an_edit_never_overwrites_what_it_did_not_see() {
    let fixture = Fixture::new();
    let (daemon, client) = daemon(&fixture).await;
    client.add_project(fixture.root.clone()).await.unwrap();
    graphql(&fixture, "octocat_demo_42", &github_issue(42, "Theirs", &["mona"], 3));
    let mut stale = retitled("An old title", "Mine");
    stale.description = Some(Edit {
        from: "What I opened".to_owned(),
        to: "Mine".to_owned(),
    });
    let url = page(42);

    let conflict = client.update_forge_issue(&url, None, stale).await.unwrap();

    assert_eq!(
        conflict.outcome,
        ForgeIssueOutcome::Conflict {
            changed: vec![ForgeIssueField::Title, ForgeIssueField::Description]
        }
    );
    assert_eq!(conflict.detail.detail.description.as_deref(), Some("Theirs"));
    let another = Some("I_1".to_owned());
    let patch = retitled("Retry uploads", "Mine");
    assert!(refused(
        client.update_forge_issue(&url, another, patch.clone()).await,
        &ForgeIssueRefusal::NotFound
    ));
    let pull = json!({"data": {"viewer": {"login": "mona"}, "repository": {
        "isArchived": false,
        "assignableUsers": {"nodes": []},
        "issueOrPullRequest": {"__typename": "PullRequest"},
    }}});
    graphql(&fixture, "octocat_demo_1", &pull);
    assert!(refused(
        client.update_forge_issue(&page(1), None, patch.clone()).await,
        &ForgeIssueRefusal::NotAnIssue
    ));
    let mut theirs = github_issue(42, "Theirs", &["mona"], 3);
    theirs["data"]["repository"]["issueOrPullRequest"]["viewerCanAssign"] = json!(false);
    graphql(&fixture, "octocat_demo_42", &theirs);
    assert!(refused(
        client.update_forge_issue(&url, None, tick("hubot", true)).await,
        &ForgeIssueRefusal::Denied
    ));
    assert!(sent(&fixture, Forge::Github).is_empty(), "nothing was written");
    daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_tick_keeps_the_others_and_says_what_the_forge_dropped() {
    let fixture = Fixture::new();
    let (daemon, client) = daemon(&fixture).await;
    client.add_project(fixture.root.clone()).await.unwrap();
    graphql(&fixture, "octocat_demo_42", &github_issue(42, "Text", &["mona"], 3));
    patched(&fixture, 42, "Retry uploads", "Text", "open", &["mona"]);

    let partly = client
        .update_forge_issue(&page(42), None, tick("hubot", true))
        .await
        .unwrap();

    assert_eq!(
        partly.outcome,
        ForgeIssueOutcome::Partly {
            dropped: vec![ForgeIssueField::Assignee]
        }
    );
    assert_eq!(partly.detail.assignees.len(), 1);
    assert_eq!(
        sent(&fixture, Forge::Github),
        [json!({"assignees": ["mona", "hubot"]})]
    );
    let url = page(42);
    let same = client.update_forge_issue(&url, None, tick("mona", true));
    assert_eq!(same.await.unwrap().outcome, ForgeIssueOutcome::Saved);
    assert_eq!(sent(&fixture, Forge::Github).len(), 1, "nothing to write");
    daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_gitlab_edit_is_one_write_to_the_project_s_number() {
    let fixture = Fixture::new();
    let lab = clone(&fixture, "lab", "https://gitlab.com/group/proj.git");
    let (daemon, client) = daemon(&fixture).await;
    client.add_project(lab).await.unwrap();
    gitlab_issue_42(&fixture, "issue");
    fixture.gitlab_get("projects/5/members/all/7", r#"{"access_level":30}"#);
    let mut answer = gitlab_row(42, "Retry all uploads", "issue", "closed", 4);
    answer["description"] = json!("Text");
    answer["assignees"] = json!([{"id": 9, "username": "author", "name": "An Author"}]);
    fixture.write_api(
        Forge::Gitlab,
        "PUT",
        "projects/5/issues/42",
        200,
        None,
        &answer.to_string(),
    );
    let mut patch = retitled("Retry uploads", "Retry all uploads");
    patch.open = Some(false);
    patch.assignee = tick("other", true).assignee;
    let url = "https://gitlab.com/group/proj/-/work_items/42";

    let saved = client
        .update_forge_issue(url, Some("942".to_owned()), patch)
        .await
        .unwrap();

    assert_eq!(
        saved.outcome,
        ForgeIssueOutcome::Partly {
            dropped: vec![ForgeIssueField::Assignee]
        }
    );
    assert_eq!(saved.detail.row.issue.state, IssueState::Completed);
    assert_eq!(
        sent(&fixture, Forge::Gitlab),
        [json!({
            "title": "Retry all uploads",
            "state_event": "close",
            "assignee_ids": [9, 8],
        })]
    );
    let writes = calls(&fixture, Forge::Gitlab, "--method PUT");
    assert_eq!(writes.len(), 1);
    assert!(!writes[0].contains("Retry all"), "no text in the arguments");
    daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_list_read_before_a_save_does_not_undo_it() {
    let fixture = Fixture::new();
    listed(
        &fixture,
        "octocat/demo",
        &[row("octocat/demo", 42, "Retry uploads", &["mona"], 3)],
    );
    let (daemon, client) = daemon(&fixture).await;
    client.add_project(fixture.root.clone()).await.unwrap();
    client.forge_issues(false).await.unwrap();
    graphql(&fixture, "octocat_demo_42", &github_issue(42, "Text", &["mona"], 3));
    patched(&fixture, 42, "Retry all uploads", "Text", "open", &["mona"]);
    let gate = fixture.gh.join("hold-list");
    assert!(Command::new("mkfifo").arg(&gate).status().unwrap().success());
    let second = Client::connect(daemon.socket(), "forge issue tests")
        .await
        .unwrap();
    let reading = tokio::spawn(async move { second.forge_issues(true).await });
    // Opening the FIFO to write returns once the held `gh` reads it.
    let open = gate.clone();
    let mut held = tokio::task::spawn_blocking(move || fs::File::options().write(true).open(open))
        .await
        .unwrap()
        .unwrap();
    fs::remove_file(&gate).unwrap();

    let patch = retitled("Retry uploads", "Retry all uploads");
    let saved = client.update_forge_issue(&page(42), None, patch).await;
    assert_eq!(saved.unwrap().outcome, ForgeIssueOutcome::Saved);
    held.write_all(b"go\n").unwrap();
    drop(held);

    let list = tokio::time::timeout(PATIENCE, reading)
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    assert_eq!(list.rows[0].issue.title, "Retry all uploads");
    daemon.shutdown().await;
}
