//! What is read apart, what a failure and a switched account keep, the names a
//! repository goes by and the lanes a search takes.

use std::time::Duration;

use ensemblr_client::integrations::{ForgeIssueList, ForgeListing};

use super::edit::{patched, retitled};
use super::*;
use crate::support::Gate;

/// A daemon whose list answers with what it holds almost at once, so a held
/// call shows what is answered without it.
async fn hasty(fixture: &Fixture) -> (Daemon, Client) {
    let config = Config {
        forge_issues_wait: Duration::from_millis(100),
        ..fixture.config()
    };
    started(fixture, config).await
}

/// Asserts that a call still waits at the gate `held` was taken from, so what
/// was answered didn't wait for it, and lets it go on.
fn still(mut held: &fs::File) {
    let written = held.write_all(b"\n");
    assert!(written.is_ok(), "the call still waits: {written:?}");
}

/// Asks the list again and again, as the app does while a source is being read,
/// until `holds` of it.
async fn until(client: &Client, holds: impl Fn(&ForgeIssueList) -> bool) -> ForgeIssueList {
    let asked = async {
        loop {
            let list = listed_by(client, false).await;
            if holds(&list) {
                return list;
            }
        }
    };
    tokio::time::timeout(PATIENCE, asked).await.unwrap()
}

/// Whether no source of `list` is still being read.
fn read(list: &ForgeIssueList) -> bool {
    list.sources.iter().all(|source| !source.refreshing)
}

/// Whether `list` has the rows of exactly `wanted`, in that order.
fn shows(list: &ForgeIssueList, wanted: &[(&str, u64)]) -> bool {
    let found = numbers(list);
    let found = found.iter().map(|(id, number)| (id.as_str(), *number));
    found.eq(wanted.iter().copied())
}

/// The demo repository's one issue, listed and readable in full.
fn demo_issue(fixture: &Fixture) {
    let rows = [row("octocat/demo", 1, "Demo's", &[], 3)];
    listed(fixture, "octocat/demo", &rows);
    graphql(fixture, "octocat_demo_1", &github_issue(1, "Text", &[], 3));
}

/// A GitLab checkout of `group/proj` and its one listed issue.
fn lab(fixture: &Fixture) -> PathBuf {
    let lab = clone(fixture, "lab", "https://gitlab.com/group/proj.git");
    let rows = json!([gitlab_row(42, "Lab's", "issue", "opened", 2)]);
    fixture.gitlab_get("projects/group%2Fproj/issues", &rows.to_string());
    lab
}

const DEMO: (&str, u64) = ("github.com/octocat/demo", 1);
const LAB: (&str, u64) = ("gitlab.com/group/proj", 42);

#[tokio::test(flavor = "multi_thread")]
async fn a_held_sign_in_check_hides_no_other_host() {
    let fixture = Fixture::new();
    demo_issue(&fixture);
    let checkout = lab(&fixture);
    let (daemon, client) = hasty(&fixture).await;
    let demo = client.add_project(fixture.root.clone()).await.unwrap().id;
    let lab = client.add_project(checkout).await.unwrap().id;
    let gate = Gate::new(fixture.glab.join("api/GET/user.hold"));

    let held = until(&client, |list| shows(list, &[DEMO])).await;
    let waiting = gate.reached().await;

    assert!(source_of(&held.sources, lab).refreshing);
    assert!(!source_of(&held.sources, demo).refreshing);
    client.forge_issue(&page(1)).await.unwrap();
    drop(waiting);
    let all = until(&client, read).await;
    assert!(shows(&all, &[DEMO, LAB]), "{:?}", numbers(&all));
    daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_held_list_hides_no_other_repository_and_a_long_poll_asks_nothing_anew() {
    let fixture = Fixture::new();
    demo_issue(&fixture);
    let slow = clone(&fixture, "slow", "https://github.com/octocat/slow.git");
    listed(
        &fixture,
        "octocat/slow",
        &[row("octocat/slow", 2, "Late", &[], 1)],
    );
    let (daemon, client) = hasty(&fixture).await;
    let demo = client.add_project(fixture.root.clone()).await.unwrap().id;
    let slow = client.add_project(slow).await.unwrap().id;
    let gate = Gate::new(fixture.gh.join("issues-octocat-slow.hold"));

    let held = until(&client, |list| shows(list, &[DEMO])).await;
    let waiting = gate.reached().await;
    for _ in 0..3 {
        listed_by(&client, false).await;
    }

    assert!(source_of(&held.sources, slow).refreshing);
    assert!(!source_of(&held.sources, demo).refreshing);
    client.forge_issue(&page(1)).await.unwrap();
    assert_eq!(calls(&fixture, Forge::Github, "api user").len(), 1);
    drop(waiting);
    let all = until(&client, read).await;
    let late = ("github.com/octocat/slow", 2);
    assert!(shows(&all, &[DEMO, late]), "{:?}", numbers(&all));
    daemon.shutdown().await;
}

/// The GitLab project `group/proj` as a fork of `upstream/proj`, which has one
/// issue, in a checkout that shows the upstream's issues.
fn fork(fixture: &Fixture) -> PathBuf {
    let checkout = clone(fixture, "lab", "https://gitlab.com/group/proj.git");
    let settings = checkout.join(".ensemblr/settings.toml");
    fs::create_dir_all(settings.parent().unwrap()).unwrap();
    fs::write(&settings, "[git]\nshow_upstream_issues = true\n").unwrap();
    fixture.gitlab_get(
        "projects/group%2Fproj",
        r#"{"id":5,"path_with_namespace":"group/proj","forked_from_project":{"id":1}}"#,
    );
    fixture.gitlab_get(
        "projects/1",
        r#"{"id":1,"path_with_namespace":"upstream/proj"}"#,
    );
    let mut issue = gitlab_row(2, "Theirs", "issue", "opened", 2);
    issue["web_url"] = json!("https://gitlab.com/upstream/proj/-/issues/2");
    fixture.gitlab_get(
        "projects/upstream%2Fproj/issues",
        &json!([issue]).to_string(),
    );
    checkout
}

const UPSTREAM: (&str, u64) = ("gitlab.com/upstream/proj", 2);

#[tokio::test(flavor = "multi_thread")]
async fn a_held_naming_hides_no_other_repository() {
    let fixture = Fixture::new();
    demo_issue(&fixture);
    let checkout = fork(&fixture);
    let (daemon, client) = hasty(&fixture).await;
    let demo = client.add_project(fixture.root.clone()).await.unwrap().id;
    let lab = client.add_project(checkout).await.unwrap().id;
    let named = fixture.api_answer(Forge::Gitlab, "GET", "projects/group%2Fproj");
    let gate = Gate::new(format!("{}.hold", named.display()));

    let held = until(&client, |list| shows(list, &[DEMO])).await;
    let waiting = gate.reached().await;

    assert!(source_of(&held.sources, lab).refreshing);
    assert!(!source_of(&held.sources, demo).refreshing);
    client.forge_issue(&page(1)).await.unwrap();
    drop(waiting);
    let all = until(&client, read).await;
    assert!(shows(&all, &[DEMO, UPSTREAM]), "{:?}", numbers(&all));
    daemon.shutdown().await;
}

/// The daemon's first request is one that waits for a held naming.
#[tokio::test(flavor = "multi_thread")]
async fn a_list_asked_while_a_naming_is_waited_for_reads_its_lists() {
    let fixture = Fixture::new();
    demo_issue(&fixture);
    let checkout = fork(&fixture);
    let (daemon, client) = hasty(&fixture).await;
    client.add_project(fixture.root.clone()).await.unwrap();
    client.add_project(checkout).await.unwrap();
    let named = fixture.api_answer(Forge::Gitlab, "GET", "projects/group%2Fproj");
    let gate = Gate::new(format!("{}.hold", named.display()));
    let other = client.clone();
    let taking = tokio::spawn(async move {
        let key = TrackerKey::Gitlab {
            repo: "gitlab.com/upstream/proj".to_owned(),
            iid: 2,
        };
        other.issue_takers(key, no_container()).await
    });
    let waiting = gate.reached().await;

    until(&client, |list| shows(list, &[DEMO])).await;

    still(&waiting);
    assert_eq!(taking.await.unwrap().unwrap().len(), 1);
    daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_sign_out_clears_a_list_that_is_still_being_read() {
    let fixture = Fixture::new();
    demo_issue(&fixture);
    let (daemon, client) = daemon(&fixture).await;
    client.add_project(fixture.root.clone()).await.unwrap();
    listed_by(&client, false).await;
    let gate = Gate::new(fixture.gh.join("issues-octocat-demo.hold"));
    let other = client.clone();
    let reading = tokio::spawn(async move { listed_by(&other, true).await });
    let waiting = gate.reached().await;

    let failing = fixture.gh.join("login.fail");
    fs::write(failing, "please run:  gh auth login\n").unwrap();
    let asked = listed_by(&client, true);
    let out = tokio::time::timeout(PATIENCE, asked).await.unwrap();

    assert!(out.rows.is_empty(), "{:?}", numbers(&out));
    assert!(read(&out), "{:?}", out.sources);
    still(&waiting);
    assert_eq!(numbers(&reading.await.unwrap()), []);
    daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_failed_parent_lookup_keeps_the_rows_until_it_recovers_or_the_remote_changes() {
    let fixture = Fixture::new();
    let checkout = fork(&fixture);
    let (daemon, client) = daemon(&fixture).await;
    let lab = client.add_project(checkout.clone()).await.unwrap().id;
    let parent = fixture.api_answer(Forge::Gitlab, "GET", "projects/1");
    let failing = format!("{}.status", parent.display());
    let takers = || {
        let key = TrackerKey::Gitlab {
            repo: "gitlab.com/upstream/proj".to_owned(),
            iid: 2,
        };
        client.issue_takers(key, no_container())
    };
    let first = listed_by(&client, false).await;
    assert!(shows(&first, &[UPSTREAM]), "{:?}", numbers(&first));

    fs::write(&failing, "500").unwrap();
    let kept = listed_by(&client, true).await;

    assert!(shows(&kept, &[UPSTREAM]), "{:?}", numbers(&kept));
    let failed = source_of(&kept.sources, lab);
    assert_eq!(failed.failure, Some(SourceProblem::GlabFailed));
    assert_eq!(takers().await.unwrap(), [lab], "nothing of it changed");

    fs::remove_file(&failing).unwrap();
    let recovered = listed_by(&client, false).await;
    assert_eq!(source_of(&recovered.sources, lab).failure, None);

    fs::write(&failing, "500").unwrap();
    git(&checkout, &["config", "ensemblr.changed", "yes"]);
    assert_eq!(
        takers().await.unwrap(),
        [],
        "a changed remote trusts nothing"
    );
    let dropped = listed_by(&client, false).await;
    assert!(dropped.rows.is_empty(), "{:?}", numbers(&dropped));
    assert_eq!(
        source_of(&dropped.sources, lab).failure,
        Some(SourceProblem::GlabFailed)
    );

    fs::remove_file(&failing).unwrap();
    let back = listed_by(&client, false).await;
    assert!(shows(&back, &[UPSTREAM]), "{:?}", numbers(&back));
    client.remove_project(lab).await.unwrap();
    let removed = listed_by(&client, false).await;
    assert!(removed.rows.is_empty() && removed.repositories.is_empty());
    daemon.shutdown().await;
}

/// Mona's list is being read when `gh` is switched to hubot.
#[tokio::test(flavor = "multi_thread")]
async fn a_switched_user_s_first_answer_holds_no_row_of_the_last() {
    let fixture = Fixture::new();
    listed(
        &fixture,
        "octocat/demo",
        &[row("octocat/demo", 1, "Mona's", &["mona"], 3)],
    );
    let (daemon, client) = daemon(&fixture).await;
    client.add_project(fixture.root.clone()).await.unwrap();
    let gate = Gate::new(fixture.gh.join("issues-octocat-demo.hold"));
    let other = client.clone();
    let monas = tokio::spawn(async move { listed_by(&other, false).await });
    let waiting = gate.reached().await;

    fs::write(fixture.gh.join("login"), "hubot\n").unwrap();
    listed(
        &fixture,
        "octocat/demo",
        &[row("octocat/demo", 2, "Hubot's", &["hubot"], 3)],
    );
    let hubots = listed_by(&client, true).await;

    let hubot = [("github.com/octocat/demo", 2)];
    assert!(shows(&hubots, &hubot), "{:?}", numbers(&hubots));
    assert_eq!(viewers(&hubots), [Some("hubot")]);
    still(&waiting);
    assert!(shows(&monas.await.unwrap(), &hubot));
    let after = listed_by(&client, false).await;
    assert!(
        shows(&after, &hubot),
        "the read that was replaced adds none"
    );
    daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_passing_sign_in_failure_keeps_rows_in_the_list_and_the_search() {
    let fixture = Fixture::new();
    demo_issue(&fixture);
    let (daemon, client) = daemon(&fixture).await;
    let demo = client.add_project(fixture.root.clone()).await.unwrap().id;
    let found = json!({"total_count": 1, "items": [{
        "number": 9,
        "node_id": "I_9",
        "title": "Closed",
        "html_url": page(9),
        "updated_at": "2026-12-09T10:00:00Z",
        "state": "closed",
        "assignees": [],
    }]});
    fixture.write_api(
        Forge::Github,
        "GET",
        "search/issues",
        200,
        None,
        &found.to_string(),
    );
    listed_by(&client, false).await;
    let failing = fixture.gh.join("login.fail");

    fs::write(&failing, "error connecting to api.github.com\n").unwrap();
    let list = listed_by(&client, false).await;
    let search = client.search_forge_issues("closed", None, None);
    let search = search.await.unwrap();

    for (answer, number) in [(&list, 1), (&search, 9)] {
        assert!(shows(answer, &[("github.com/octocat/demo", number)]));
        assert_eq!(viewers(answer), [Some("mona")]);
        let failure = &source_of(&answer.sources, demo).failure;
        assert_eq!(failure, &Some(SourceProblem::GhFailed));
    }

    fs::write(&failing, "please run:  gh auth login\n").unwrap();
    let search = client.search_forge_issues("closed", None, None);
    let search = search.await.unwrap();
    let list = listed_by(&client, false).await;

    for answer in [&list, &search] {
        assert!(answer.rows.is_empty(), "{:?}", numbers(answer));
        assert_eq!(viewers(answer), [None]);
        let failure = &source_of(&answer.sources, demo).failure;
        assert_eq!(failure, &Some(SourceProblem::GhNotAuthenticated));
    }
    daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_search_names_a_repository_by_the_name_it_goes_by_now() {
    let fixture = Fixture::new();
    let (daemon, client) = daemon(&fixture).await;
    client.add_project(fixture.root.clone()).await.unwrap();
    fixture.write_api(
        Forge::Github,
        "GET",
        "search/issues",
        200,
        None,
        r#"{"total_count":0,"items":[]}"#,
    );
    let called = |name: &str| {
        let rows = [row(name, 1, "Moved", &[], 1)];
        listed(&fixture, "octocat/demo", &rows);
    };
    let asked = async || {
        listed_by(&client, true).await;
        let demo = Some("github.com/octocat/demo".to_owned());
        let search = client.search_forge_issues("moved", None, demo);
        search.await.unwrap();
        calls(&fixture, Forge::Github, "search/issues")
            .pop()
            .unwrap()
    };
    let qualifier = |name: &str| format!("repo%3Aoctocat%2F{name}+is%3Aissue");

    for name in ["demo", "beta", "zeta"] {
        called(&format!("octocat/{name}"));
        let call = asked().await;
        assert!(call.contains(&qualifier(name)), "{name}: {call}");
    }
    let beta = clone(&fixture, "beta", "https://github.com/octocat/beta.git");
    listed(
        &fixture,
        "octocat/beta",
        &[row("octocat/beta", 7, "Another", &[], 2)],
    );
    client.add_project(beta).await.unwrap();
    let call = asked().await;
    assert!(call.contains(&qualifier("zeta")), "{call}");
    called("octocat/demo");
    let call = asked().await;
    assert!(call.contains(&qualifier("demo")), "{call}");
    daemon.shutdown().await;
}

/// Every search of six GitLab projects is held, more than the host has lanes of
/// either kind, while an issue is read and saved.
#[tokio::test(flavor = "multi_thread")]
async fn a_queued_search_leaves_a_lane_for_a_detail_and_a_save() {
    let fixture = Fixture::new();
    let mut checkouts = vec![clone(&fixture, "lab", "https://gitlab.com/group/proj.git")];
    for n in 0..5 {
        let name = format!("p{n}");
        let url = format!("https://gitlab.com/group/{name}.git");
        checkouts.push(clone(&fixture, &name, &url));
    }
    let (daemon, client) = daemon(&fixture).await;
    for checkout in checkouts {
        client.add_project(checkout).await.unwrap();
    }
    gitlab_issue_42(&fixture, "issue");
    fixture.gitlab_get("projects/5/members/all/7", r#"{"access_level":30}"#);
    let mut answer = gitlab_row(42, "Retry all uploads", "issue", "opened", 4);
    answer["description"] = json!("Text");
    fixture.write_api(
        Forge::Gitlab,
        "PUT",
        "projects/5/issues/42",
        200,
        None,
        &answer.to_string(),
    );
    let gate = Gate::new(fixture.glab.join("search.hold"));
    let searching = ["42", "retry"].map(|term| {
        let client = client.clone();
        tokio::spawn(async move { client.search_forge_issues(term, None, None).await })
    });
    let held = async {
        while calls(&fixture, Forge::Gitlab, "search=").len() < 4 {
            tokio::task::yield_now().await;
        }
    };
    tokio::time::timeout(PATIENCE, held).await.unwrap();

    let url = "https://gitlab.com/group/proj/-/issues/42";
    let used = async {
        client.forge_issue(url).await.unwrap();
        let patch = ForgeIssuePatch {
            title: Some(Edit {
                from: "Retry uploads".to_owned(),
                to: "Retry all uploads".to_owned(),
            }),
            ..ForgeIssuePatch::default()
        };
        client.update_forge_issue(url, None, None, patch).await
    };
    let saved = tokio::time::timeout(PATIENCE, used).await;

    assert_eq!(saved.unwrap().unwrap().outcome, ForgeIssueOutcome::Saved);
    let mut waiting = gate.reached().await;
    waiting.write_all(&[b'\n'; 16]).unwrap();
    for search in searching {
        search.await.unwrap().unwrap();
    }
    daemon.shutdown().await;
}

/// The revision and list of `listing`, or nothing when it says nothing
/// changed.
fn told(listing: ForgeListing) -> Option<(u64, ForgeIssueList)> {
    match listing {
        ForgeListing::List { revision, list } => Some((revision, list)),
        ForgeListing::Unchanged => None,
    }
}

/// Follows the list from `answer`, as the app does, until `holds` of it.
async fn followed(
    client: &Client,
    answer: (u64, ForgeIssueList),
    holds: impl Fn(&ForgeIssueList) -> bool,
) -> (u64, ForgeIssueList) {
    let asked = async {
        let (mut seen, mut list) = answer;
        while !holds(&list) {
            if let Some(next) = told(client.forge_issues_since(seen).await.unwrap()) {
                (seen, list) = next;
            }
        }
        (seen, list)
    };
    tokio::time::timeout(PATIENCE, asked).await.unwrap()
}

/// The demo repository and `octocat/slow`, whose list is held, under one
/// daemon.
struct Slowed {
    daemon: Daemon,
    client: Client,
    demo: ProjectId,
    slow: ProjectId,
    held: fs::File,
    /// An answer in which only the held list is still being read.
    answer: (u64, ForgeIssueList),
}

/// Starts [`Slowed`] under a daemon of `config`.
async fn slowed(fixture: &Fixture, config: Config) -> Slowed {
    demo_issue(fixture);
    let checkout = clone(fixture, "slow", "https://github.com/octocat/slow.git");
    let rows = [row("octocat/slow", 2, "Late", &[], 1)];
    listed(fixture, "octocat/slow", &rows);
    let (daemon, client) = started(fixture, config).await;
    let demo = client.add_project(fixture.root.clone()).await.unwrap().id;
    let slow = client.add_project(checkout).await.unwrap().id;
    let gate = Gate::new(fixture.gh.join("issues-octocat-slow.hold"));
    let first = told(client.forge_issues(false).await.unwrap()).unwrap();
    let held = gate.reached().await;
    let answer = followed(&client, first, |list| {
        shows(list, &[DEMO]) && !source_of(&list.sources, demo).refreshing
    })
    .await;
    Slowed {
        daemon,
        client,
        demo,
        slow,
        held,
        answer,
    }
}

/// A daemon whose first answer and follow-ups both give up almost at once.
fn brisk(fixture: &Fixture) -> Config {
    Config {
        forge_issues_follow_wait: Duration::from_millis(100),
        ..patient(fixture)
    }
}

/// A daemon whose first answer gives up almost at once, while a follow-up
/// waits for a change.
fn patient(fixture: &Fixture) -> Config {
    Config {
        forge_issues_wait: Duration::from_millis(100),
        ..fixture.config()
    }
}

const LATE: (&str, u64) = ("github.com/octocat/slow", 2);

/// How often the view read the list of `octocat/{name}`.
fn list_reads(fixture: &Fixture, name: &str) -> usize {
    let repository = format!("github.com/octocat/{name} ");
    calls(fixture, Forge::Github, "sort:updated-desc --limit")
        .iter()
        .filter(|line| !line.contains("no:assignee") && line.contains(&repository))
        .count()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_follow_up_sends_the_rows_only_when_they_changed_and_starts_no_round() {
    let fixture = Fixture::new();
    let slowed = slowed(&fixture, brisk(&fixture)).await;
    let (client, seen) = (&slowed.client, slowed.answer.0);

    for _ in 0..3 {
        let answer = client.forge_issues_since(seen).await.unwrap();
        assert_eq!(answer, ForgeListing::Unchanged);
    }

    drop(slowed.held);
    let late = |list: &ForgeIssueList| {
        shows(list, &[DEMO, LATE]) && !source_of(&list.sources, slowed.slow).refreshing
    };
    let (last, _) = followed(client, slowed.answer, late).await;
    let missed = told(client.forge_issues_since(seen).await.unwrap()).unwrap();
    assert!(late(&missed.1), "{:?}", numbers(&missed.1));
    let quiet = client.forge_issues_since(last).await.unwrap();
    assert_eq!(quiet, ForgeListing::Unchanged);
    assert_eq!(calls(&fixture, Forge::Github, "api user").len(), 1);
    assert_eq!(list_reads(&fixture, "demo"), 1);
    assert_eq!(list_reads(&fixture, "slow"), 1);

    client.remove_project(slowed.slow).await.unwrap();
    let removed = told(client.forge_issues_since(last).await.unwrap()).unwrap();
    assert!(shows(&removed.1, &[DEMO]), "{:?}", numbers(&removed.1));
    slowed.daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_waiting_follow_up_is_told_of_a_save_while_a_list_is_held() {
    let fixture = Fixture::new();
    let slowed = slowed(&fixture, patient(&fixture)).await;
    patched(&fixture, 1, "Renamed", "Text", "open", &[]);
    let other = slowed.client.clone();
    let answer = slowed.answer.clone();
    let following = tokio::spawn(async move {
        let renamed = |list: &ForgeIssueList| list.rows.iter().any(|r| r.issue.title == "Renamed");
        followed(&other, answer, renamed).await
    });

    let patch = retitled("Retry uploads", "Renamed");
    let saved = slowed
        .client
        .update_forge_issue(&page(1), None, None, patch)
        .await;

    assert_eq!(saved.unwrap().outcome, ForgeIssueOutcome::Saved);
    let (_, list) = following.await.unwrap();
    assert!(source_of(&list.sources, slowed.slow).refreshing);
    still(&slowed.held);
    slowed.daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_forced_read_while_a_follow_up_waits_reads_again_and_reaches_it() {
    let fixture = Fixture::new();
    let slowed = slowed(&fixture, patient(&fixture)).await;
    let rows = [row("octocat/demo", 1, "Renamed", &[], 4)];
    listed(&fixture, "octocat/demo", &rows);
    let renamed = |list: &ForgeIssueList| {
        list.rows.iter().any(|row| row.issue.title == "Renamed")
            && !source_of(&list.sources, slowed.demo).refreshing
    };
    let other = slowed.client.clone();
    let seen = slowed.answer.0;
    let following = tokio::spawn(async move { other.forge_issues_since(seen).await });

    let forced = told(slowed.client.forge_issues(true).await.unwrap()).unwrap();

    let first = following.await.unwrap().unwrap();
    assert!(told(first).is_some());
    followed(&slowed.client, forced, renamed).await;
    assert_eq!(list_reads(&fixture, "demo"), 2);
    assert_eq!(list_reads(&fixture, "slow"), 1);
    still(&slowed.held);
    slowed.daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_stopping_daemon_answers_a_waiting_follow_up() {
    let fixture = Fixture::new();
    let slowed = slowed(&fixture, patient(&fixture)).await;
    let mut following = std::pin::pin!(slowed.client.forge_issues_since(slowed.answer.0));
    let sent = tokio::time::timeout(Duration::ZERO, &mut following).await;
    assert!(sent.is_err());
    slowed.client.forge_issue(&page(1)).await.unwrap();

    slowed.daemon.shutdown().await;

    assert!(told(following.await.unwrap()).is_some());
    drop(slowed.held);
}

/// A closed GitHub issue of the demo repository, as its search finds it.
fn closed_hit(fixture: &Fixture) {
    let found = json!({"total_count": 1, "items": [{
        "number": 9,
        "node_id": "I_9",
        "title": "Closed",
        "html_url": page(9),
        "updated_at": "2026-12-09T10:00:00Z",
        "state": "closed",
        "assignees": [],
    }]});
    fixture.write_api(
        Forge::Github,
        "GET",
        "search/issues",
        200,
        None,
        &found.to_string(),
    );
}

const HIT: (&str, u64) = ("github.com/octocat/demo", 9);

/// GitHub and GitLab Projects, both listed, under a daemon of `config`, with
/// a closed hit for GitHub's search; and the two Projects.
async fn searchable(fixture: &Fixture, config: Config) -> (Daemon, Client, ProjectId, ProjectId) {
    demo_issue(fixture);
    closed_hit(fixture);
    let checkout = lab(fixture);
    let (daemon, client) = started(fixture, config).await;
    let demo = client.add_project(fixture.root.clone()).await.unwrap().id;
    let lab = client.add_project(checkout).await.unwrap().id;
    listed_by(&client, false).await;
    (daemon, client, demo, lab)
}

/// GitLab is held at its sign-in check, then at its search.
#[tokio::test(flavor = "multi_thread")]
async fn a_search_answers_by_its_deadline_with_the_hits_it_has() {
    let fixture = Fixture::new();
    let config = Config {
        forge_search_wait: Duration::from_secs(5),
        ..fixture.config()
    };
    let (daemon, client, demo, lab) = searchable(&fixture, config).await;

    for held in ["api/GET/user.hold", "search.hold"] {
        let gate = Gate::new(fixture.glab.join(held));
        let other = client.clone();
        let searching =
            tokio::spawn(async move { other.search_forge_issues("closed", None, None).await });
        let waiting = gate.reached().await;

        let found = tokio::time::timeout(PATIENCE, searching).await;
        let found = found.unwrap().unwrap().unwrap();

        assert!(shows(&found, &[HIT]), "{held}: {:?}", numbers(&found));
        assert_eq!(source_of(&found.sources, demo).failure, None, "{held}");
        let failure = &source_of(&found.sources, lab).failure;
        assert_eq!(failure, &Some(SourceProblem::GlabFailed), "{held}");
        assert_eq!(viewers(&found), [Some("mona"), Some("tanuki")], "{held}");
        let searched = calls(&fixture, Forge::Gitlab, "search=").len();
        assert_eq!(searched, usize::from(held == "search.hold"), "{held}");
        drop(waiting);
    }

    let next = client.search_forge_issues("retry", None, None);
    let next = tokio::time::timeout(PATIENCE, next).await.unwrap().unwrap();
    assert!(shows(&next, &[HIT, LAB]), "{:?}", numbers(&next));
    assert_eq!(source_of(&next.sources, lab).failure, None);
    daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_search_asks_nothing_of_a_signed_out_host() {
    let fixture = Fixture::new();
    let (daemon, client, _, lab) = searchable(&fixture, fixture.config()).await;
    fixture.write_api(Forge::Gitlab, "GET", "user", 401, None, "{}");

    let found = client.search_forge_issues("closed", None, None);
    let found = found.await.unwrap();

    assert!(shows(&found, &[HIT]), "{:?}", numbers(&found));
    assert!(matches!(
        source_of(&found.sources, lab).failure,
        Some(SourceProblem::GlabNotAuthenticated { .. })
    ));
    let searched = calls(&fixture, Forge::Gitlab, "search=");
    assert!(searched.is_empty(), "{searched:?}");
    daemon.shutdown().await;
}

/// The refusal in `answer`.
fn refusal_of<T: std::fmt::Debug>(answer: Result<T, ClientError>) -> ForgeIssueRefusal {
    match answer {
        Err(ClientError::Daemon(Failure::Integrations(IntegrationsFailure::ForgeIssue {
            refusal,
        }))) => refusal,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_read_of_an_unmatched_page_doesnt_wait_out_an_unrelated_naming() {
    let fixture = Fixture::new();
    demo_issue(&fixture);
    let checkout = fork(&fixture);
    let (daemon, client) = hasty(&fixture).await;
    client.add_project(fixture.root.clone()).await.unwrap();
    client.add_project(checkout).await.unwrap();
    let named = fixture.api_answer(Forge::Gitlab, "GET", "projects/group%2Fproj");
    let gate = Gate::new(format!("{}.hold", named.display()));
    until(&client, |list| shows(list, &[DEMO])).await;
    let waiting = gate.reached().await;
    let elsewhere = "https://github.com/acme/elsewhere/issues/1";
    let other = client.clone();
    let editing = tokio::spawn(async move {
        let patch = retitled("Old", "New");
        other.update_forge_issue(elsewhere, None, None, patch).await
    });

    let read = tokio::time::timeout(PATIENCE, client.forge_issue(elsewhere));
    let read = refusal_of(read.await.unwrap());

    let problem = SourceProblem::GhFailed;
    assert_eq!(read, ForgeIssueRefusal::Unread { problem });
    client.forge_issue(&page(1)).await.unwrap();
    assert!(!editing.is_finished(), "an edit waits for the naming");
    drop(waiting);
    let edited = refusal_of(editing.await.unwrap());
    assert_eq!(edited, ForgeIssueRefusal::UnknownRepository);
    let read = refusal_of(client.forge_issue(elsewhere).await);
    assert_eq!(read, ForgeIssueRefusal::UnknownRepository);
    daemon.shutdown().await;
}

/// Mona's list is being read when a read of one issue finds `gh` switched to
/// hubot.
#[tokio::test(flavor = "multi_thread")]
async fn a_switch_a_detail_read_finds_reads_the_list_again_as_the_new_user() {
    let fixture = Fixture::new();
    let monas_rows = [row("octocat/demo", 1, "Mona's", &["mona"], 3)];
    listed(&fixture, "octocat/demo", &monas_rows);
    let (daemon, client) = daemon(&fixture).await;
    client.add_project(fixture.root.clone()).await.unwrap();
    let gate = Gate::new(fixture.gh.join("issues-octocat-demo.hold"));
    let other = client.clone();
    let monas = tokio::spawn(async move { listed_by(&other, false).await });
    let waiting = gate.reached().await;

    fs::write(fixture.gh.join("login"), "hubot\n").unwrap();
    let hubots_rows = [row("octocat/demo", 2, "Hubot's", &["hubot"], 3)];
    listed(&fixture, "octocat/demo", &hubots_rows);
    let mut detail = github_issue(1, "Text", &[], 3);
    detail["data"]["viewer"]["login"] = json!("hubot");
    graphql(&fixture, "octocat_demo_1", &detail);
    client.forge_issue(&page(1)).await.unwrap();
    drop(waiting);

    let list = tokio::time::timeout(PATIENCE, monas)
        .await
        .unwrap()
        .unwrap();
    let hubots = [("github.com/octocat/demo", 2)];
    assert!(shows(&list, &hubots), "{:?}", numbers(&list));
    assert_eq!(viewers(&list), [Some("hubot")]);
    assert_eq!(list_reads(&fixture, "demo"), 2);
    daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_sign_out_outranks_a_parent_lookup_that_fails_in_passing() {
    let fixture = Fixture::new();
    let checkout = fork(&fixture);
    let (daemon, client) = daemon(&fixture).await;
    let lab = client.add_project(checkout).await.unwrap().id;
    let parent = fixture.api_answer(Forge::Gitlab, "GET", "projects/1");
    listed_by(&client, false).await;
    fs::write(format!("{}.status", parent.display()), "500").unwrap();
    let kept = listed_by(&client, true).await;
    let passing = source_of(&kept.sources, lab).clone();

    fixture.write_api(Forge::Gitlab, "GET", "user", 401, None, "{}");
    let out = listed_by(&client, true).await;

    assert!(out.rows.is_empty(), "{:?}", numbers(&out));
    let failed = source_of(&out.sources, lab);
    assert!(
        matches!(&failed.failure, Some(problem) if problem.signs_out()),
        "{failed:?}"
    );
    assert!(failed.failure_since > passing.failure_since, "{failed:?}");
    daemon.shutdown().await;
}
