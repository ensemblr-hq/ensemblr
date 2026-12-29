//! GitHub and GitLab issues in the Issues view through the socket (ADR 0314):
//! one list per repository however many Projects read it, its failures its
//! own, only repositories of this daemon's Projects acted on, and nothing of
//! it in the Backlog. The fake `gh` and `glab` stand in for the forges;
//! nothing reaches the network.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

mod detail;
mod edit;
mod refresh;

use std::fs;
use std::io::Write as _;
use std::path::PathBuf;
use std::process::Command;

use ensemblr_client::integrations::{
    ForgeIssueField, ForgeIssueList, ForgeIssueOutcome, ForgeIssuePatch, ForgeIssueRefusal,
    ForgeIssueRights, ForgeListing, IntegrationsFailure, SourceFreshness, SourceProblem,
    TrackerSource, TrackersEvent,
};
use ensemblr_client::{Client, ClientError};
use ensemblr_core::ProjectId;
use ensemblr_core::forge::Forge;
use ensemblr_core::integrations::{IssueContainer, IssueState, TrackerKey};
use ensemblr_daemon::{Config, Daemon};
use ensemblr_protocol::{AssigneeTick, BlobPlace, Edit, Failure};
use serde_json::{Value, json};

use crate::support::{Fixture, PATIENCE, git, path};

/// A daemon on `fixture`, its GitHub user `mona` and GitLab user `tanuki`,
/// and a client of it through the socket.
async fn daemon(fixture: &Fixture) -> (Daemon, Client) {
    started(fixture, fixture.config()).await
}

/// [`daemon`] with `config`.
async fn started(fixture: &Fixture, config: Config) -> (Daemon, Client) {
    fs::write(fixture.gh.join("login"), "mona\n").unwrap();
    fixture.gitlab_get("user", r#"{"id":7,"username":"tanuki"}"#);
    let daemon = Daemon::start(config).await.unwrap();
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

/// The list `listing` carries.
fn carried(listing: ForgeListing) -> ForgeIssueList {
    match listing {
        ForgeListing::List { list, .. } => list,
        ForgeListing::Unchanged => panic!("a request that follows none was told of no change"),
    }
}

/// The list a request that follows none is answered with, forced when
/// `force`.
async fn listed_by(client: &Client, force: bool) -> ForgeIssueList {
    carried(client.forge_issues(force).await.unwrap())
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

/// Who each repository of `list` was read as.
fn viewers(list: &ForgeIssueList) -> Vec<Option<&str>> {
    let repositories = list.repositories.iter();
    repositories.map(|held| held.viewer.as_deref()).collect()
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
fn unknown<T: std::fmt::Debug>(result: &Result<T, ClientError>) -> bool {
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

    let list = listed_by(&client, false).await;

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
    assert!(list.cut.is_empty(), "{:?}", list.cut);
    let takers = client.issue_takers(github("Octocat/Demo", 42), no_container());
    assert_eq!(takers.await.unwrap(), both);

    let asked = view_lists(&fixture);
    assert_eq!(asked, 2, "one list per GitHub repository");
    listed_by(&client, false).await;
    assert_eq!(view_lists(&fixture), asked, "kept for five minutes");
    listed_by(&client, true).await;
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
    let first = listed_by(&client, false).await;
    assert_eq!(first.rows.len(), 2);
    assert_eq!(source_of(&first.sources, quiet).failure, None);
    assert_eq!(first.repositories.len(), 3);

    fs::write(
        fixture.gh.join("issues-octocat-broken.fail"),
        "GraphQL: something broke\n",
    )
    .unwrap();
    let after = listed_by(&client, true).await;
    assert_eq!(after.rows.len(), 2, "the last rows stay");
    let failed = source_of(&after.sources, broken);
    assert_eq!(failed.failure, Some(SourceProblem::GhFailed));
    assert!(failed.failure_since.is_some());
    assert_eq!(source_of(&after.sources, demo).failure, None);

    let listed_before = view_lists(&fixture);
    fs::write(fixture.gh.join("login"), "hubot\n").unwrap();
    let other_user = listed_by(&client, false).await;
    assert!(
        view_lists(&fixture) > listed_before,
        "another user reads anew"
    );
    assert_eq!(other_user.rows.len(), 1, "no row of the last user is kept");
    assert_eq!(other_user.rows[0].issue.viewer.as_deref(), Some("hubot"));
    assert_eq!(viewers(&other_user), [Some("hubot"); 3]);

    fs::write(
        fixture.gh.join("login.fail"),
        "To get started with GitHub CLI, please run:  gh auth login\n",
    )
    .unwrap();
    let signed_out = listed_by(&client, false).await;
    assert!(signed_out.rows.is_empty(), "{:?}", signed_out.rows);
    assert_eq!(viewers(&signed_out), [None; 3]);
    assert_eq!(
        source_of(&signed_out.sources, demo).failure,
        Some(SourceProblem::GhNotAuthenticated)
    );

    fs::remove_file(fixture.gh.join("login.fail")).unwrap();
    let back = listed_by(&client, false).await;
    assert!(!back.rows.is_empty(), "{back:?}");
    fs::remove_file(fixture.temp.path().join("bin/gh")).unwrap();
    let missing = listed_by(&client, false).await;
    assert!(missing.rows.is_empty(), "{:?}", missing.rows);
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

    let list = listed_by(&client, false).await;

    let moved = &list.rows[0].issue;
    assert_eq!(moved.url, "https://github.com/octocat/renamed/issues/1");
    assert_eq!(
        moved.container.as_ref().unwrap().id,
        "github.com/octocat/demo"
    );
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
    let both = listed_by(&client, false).await;
    assert_eq!(both.repositories.len(), 2);
    let takers = client.issue_takers(github("octocat/renamed", 1), no_container());
    assert_eq!(takers.await.unwrap(), [new], "a name's own repository wins");

    client.remove_project(new).await.unwrap();
    let after = listed_by(&client, false).await;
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
        assert!(unknown(&client.forge_issue(url).await), "{url}");
        let update = client.update_forge_issue(url, None, None, ForgeIssuePatch::default());
        assert!(unknown(&update.await), "{url}");
    }
    let asked = calls(&fixture, Forge::Github, "graphql");
    assert!(asked.is_empty(), "{asked:?}");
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
    assert_eq!(viewers(&list), [Some("mona"), Some("tanuki")]);
    let asked = calls(&fixture, Forge::Github, "search/issues");
    assert!(asked[0].contains("%22retry%22+%22repo%3Ax%2Fy%22+repo%3Aoctocat%2Fdemo+is%3Aissue"));
    let asked = calls(&fixture, Forge::Gitlab, "search=");
    assert!(
        asked[0].contains("search=retry+repo%3Ax%2Fy+%22"),
        "{asked:?}"
    );

    fixture.write_api(Forge::Github, "GET", "search/issues", 500, None, "{}");
    let part = client
        .search_forge_issues("retry", None, None)
        .await
        .unwrap();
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
    let hits = github_only.await.unwrap().rows;
    assert!(hits.is_empty(), "{hits:?}");
    daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_number_finds_the_issue_that_has_it() {
    let fixture = Fixture::new();
    let lab = clone(&fixture, "lab", "https://gitlab.com/group/proj.git");
    let (daemon, client) = daemon(&fixture).await;
    let none = r#"{"total_count":0,"items":[]}"#;
    fixture.write_api(Forge::Github, "GET", "search/issues", 200, None, none);
    let named = json!([gitlab_row(42, "Named", "issue", "closed", 1)]);
    let mentions = json!([
        gitlab_row(42, "Named", "issue", "closed", 1),
        gitlab_row(7, "After 42", "issue", "opened", 2),
    ]);
    fixture.gitlab_get("projects/group%2Fproj/issues", &named.to_string());
    fixture.gitlab_get("projects/group%2Fproj/issues.search", &mentions.to_string());
    client.add_project(fixture.root.clone()).await.unwrap();
    client.add_project(lab).await.unwrap();

    for term in ["#42", " 42 "] {
        let search = client.search_forge_issues(term, None, None);
        let found = numbers(&search.await.unwrap());

        let project = "gitlab.com/group/proj".to_owned();
        assert_eq!(found, [(project.clone(), 7), (project, 42)], "{term}");
    }
    assert_eq!(calls(&fixture, Forge::Gitlab, "iids[]=42").len(), 2);
    let asked = calls(&fixture, Forge::Github, "search/issues");
    assert!(
        asked.iter().all(|call| !call.contains("sort=")),
        "GitHub puts the issue of that number first only by best match: {asked:?}"
    );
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
fn comment(id: &str, author: &Value) -> Value {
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
