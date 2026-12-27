//! Which repository a pickup reads (ADR 0275): the one the verified settings
//! name, identified as any forge call identifies it, and never "no issues"
//! when it couldn't be told.

use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;
use std::time::{Duration, Instant};

use ensemblr_core::automation::state::AutomationState;
use ensemblr_core::integrations::IssueSource;
use ensemblr_core::setup::TokenSource;
use ensemblr_linear::fake::{FakeLinear, Issue, Organization, Team};
use ensemblr_protocol::{
    AutomationRequest, AutomationResponse, AutomationRunView, AutomationUpdate, PickupNotice,
    PickupReport, PickupRepository, Response, RunOutcome, SourceProblem, Update,
};

use super::fixture::{Fixture, git};
use super::pickup::{
    NO_GITHUB_HOST, PICKUP, ended, gh_answers, labelled, origin_at, picking, picking_with, ready,
    run,
};
use crate::PATIENCE;
use crate::automation::fetch;
use crate::automation::pickup::{active, holds_an_issue};
use crate::config::Config;
use crate::glab::GlabHost;
use crate::hub::tests::{subscriber, updates};
use crate::integrations::linear::tests::sign_in;
use crate::workspaces;

/// The fake `glab` the daemon's tests share.
const FAKE_GLAB: &str = include_str!("../../../tests/it/support/fake-glab");

/// A script whose Session stays at work for as long as any test runs.
pub(super) const BUSY: &str = r#"{"step":"pause","ms":600000000}"#;

/// Writes `body` as the shell script at `path`.
pub(super) fn script(path: &Path, body: &str) {
    std::fs::write(path, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

/// Points the Project's `origin` at `git@work:o/r.git`, an SSH alias git
/// reaches the fake remote through.
pub(super) fn on_an_alias(fixture: &Fixture) {
    let ssh = fixture.temp.path().join("reach.sh");
    let remote = fixture.remote();
    script(
        &ssh,
        &format!(
            "[ \"$1\" = -G ] && exit 1\nexec git upload-pack '{}'",
            remote.display()
        ),
    );
    let clone = fixture.users_checkout();
    git(
        &clone,
        &["config", "core.sshCommand", ssh.to_str().unwrap()],
    );
    git(&clone, &["remote", "set-url", "origin", "git@work:o/r.git"]);
}

/// What the fake `gh` was asked.
fn asked(fixture: &Fixture) -> String {
    std::fs::read_to_string(fixture.temp.path().join("gh/log")).unwrap_or_default()
}

/// The names Settings lists as the ready labels of the fixture's Project.
async fn labels(fixture: &Fixture) -> Vec<String> {
    match workspaces::forge_labels(&fixture.shared, fixture.project).await {
        Ok(Response::Automation(AutomationResponse::Labels { names, .. })) => names,
        other => panic!("no labels: {other:?}"),
    }
}

/// Runs `build`, already turned on, and returns its run and report.
async fn run_enabled(fixture: &Fixture) -> (AutomationRunView, PickupReport) {
    fixture.run_now("build").await.unwrap();
    ended(fixture).await
}

#[tokio::test(flavor = "multi_thread")]
async fn a_repository_behind_an_ssh_alias_is_read() {
    let fixture = picking(PICKUP).await;
    on_an_alias(&fixture);
    script(
        &fixture.temp.path().join("gh/more"),
        r#"echo '{"url":"https://github.com/o/r"}'"#,
    );
    ready(&fixture, &[(1, "One")]);

    let (run, report) = run(&fixture).await;

    assert_eq!(run.outcome, RunOutcome::Succeeded, "{:?}", run.reason);
    assert_eq!(report.started.len(), 1, "{report:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_forge_that_is_turned_off_is_not_asked_and_says_nothing() {
    let fixture = picking(&format!("{PICKUP}[git]\nforge = \"none\"\n")).await;
    ready(&fixture, &[(1, "One")]);

    let (run, report) = run(&fixture).await;

    assert_eq!(run.outcome, RunOutcome::Succeeded, "{:?}", run.reason);
    assert_eq!((report.started, report.notices), (vec![], vec![]));
    assert!(!asked(&fixture).contains("issue list"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_repository_that_cannot_be_named_fails_the_run() {
    let fixture = picking(PICKUP).await;
    fixture.enable_declared("build").await;
    on_an_alias(&fixture);
    script(
        &fixture.temp.path().join("gh/more"),
        "echo 'HTTP 502' >&2; exit 1",
    );
    ready(&fixture, &[(1, "One")]);

    let (run, report) = run_enabled(&fixture).await;

    assert_eq!(run.outcome, RunOutcome::Failed);
    assert_eq!(report.started, []);
    assert_eq!(report.notices, [PickupNotice::ForgeUnknown]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_forge_the_settings_name_that_gh_does_not_know_fails_the_run() {
    let fixture = picking(&format!("{PICKUP}[git]\nforge = \"github\"\n")).await;
    fixture.enable_declared("build").await;
    origin_at(&fixture, "", "https://git.example.org/o/r.git");
    gh_answers(&fixture, NO_GITHUB_HOST);

    let (run, report) = run_enabled(&fixture).await;

    assert_eq!(run.outcome, RunOutcome::Failed);
    assert_eq!(
        report.notices,
        [PickupNotice::Unread {
            tracker: IssueSource::Github,
            problem: SourceProblem::GhFailed,
        }]
    );
}

/// Lists `numbers` as the ready issues of the fixture's self-managed GitLab.
fn on_gitlab(fixture: &Fixture, numbers: &[u64]) {
    let api = fixture.temp.path().join("glab/api/GET");
    let rows: Vec<_> = numbers
        .iter()
        .map(|number| {
            serde_json::json!({
                "id": number,
                "iid": number,
                "title": "One",
                "web_url": format!("https://git.example.com/o/r/-/issues/{number}"),
                "labels": ["ready"],
                "updated_at": "2026-10-20T10:00:00Z",
                "author": {"username": "octocat"},
            })
        })
        .collect();
    let answers = [
        (
            "projects_o%2Fr",
            serde_json::json!({"id": 7, "path_with_namespace": "o/r"}),
        ),
        ("projects_7_labels", serde_json::json!([{"name": "ready"}])),
        ("projects_7_issues", serde_json::Value::Array(rows)),
    ];
    for (name, answer) in answers {
        std::fs::write(api.join(format!("{name}.json")), answer.to_string()).unwrap();
    }
}

/// Signs `glab` in to `hosts`, as far as the daemon knows.
fn signed_in(fixture: &Fixture, hosts: &[&str]) {
    let accounts = hosts.iter().map(|host| GlabHost {
        host: (*host).to_owned(),
        user: None,
        source: TokenSource::Stored,
    });
    fixture.shared.review.hosts.set(accounts.collect());
    fixture.shared.review.hosts.lookups.forget_unnamed();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_gitlab_issue_is_held_until_its_own_project_says_it_moved_on() {
    let fixture = picking_with(PICKUP, |config| Config {
        glab: config.gh.with_file_name("glab"),
        ..config
    })
    .await;
    std::fs::create_dir_all(fixture.temp.path().join("glab/api/GET")).unwrap();
    script(
        &fixture.temp.path().join("bin/glab"),
        FAKE_GLAB.trim_start_matches("#!/bin/sh\n"),
    );
    origin_at(&fixture, "", "https://git.example.com/o/r.git");
    signed_in(&fixture, &["git.example.com"]);
    on_gitlab(&fixture, &[1]);
    let (run, report) = run(&fixture).await;
    assert_eq!(run.outcome, RunOutcome::Succeeded, "{:?}", run.reason);
    assert_eq!(report.started.len(), 1, "{report:?}");
    until_idle(&fixture).await;
    let issue = fixture
        .temp
        .path()
        .join("glab/api/GET/projects_o%2Fr_issues_1.json");
    let says = |state: &str, label: &str| {
        let answer = serde_json::json!({"state": state, "labels": [label]});
        std::fs::write(&issue, answer.to_string()).unwrap();
    };

    assert!(
        holds_an_issue(&fixture.shared).await,
        "GitLab can't tell of it"
    );
    says("opened", "ready");
    assert!(holds_an_issue(&fixture.shared).await);
    origin_at(&fixture, "", "https://git.example.com/o/other.git");
    on_gitlab(&fixture, &[]);
    assert!(
        holds_an_issue(&fixture.shared).await,
        "another repository's list says nothing of it"
    );

    says("opened", "building");
    assert!(!holds_an_issue(&fixture.shared).await);
    says("closed", "ready");
    assert!(!holds_an_issue(&fixture.shared).await);
}

/// Waits until no pickup Session of the fixture's Project is at work.
pub(super) async fn until_idle(fixture: &Fixture) {
    let deadline = Instant::now() + PATIENCE;
    while !active(&fixture.shared, fixture.project).is_empty() {
        assert!(Instant::now() < deadline, "its Session never went idle");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

/// The fake Linear's one organization, whose team `ENG` has `issues` issues in
/// the `Ready` status.
pub(super) fn linear_with(issues: u32) -> Organization {
    let issue = |number| Issue {
        id: format!("issue-{number}"),
        identifier: format!("ENG-{number}"),
        team_id: "team-a".to_owned(),
        title: "One".to_owned(),
        state_type: "unstarted".to_owned(),
        state_name: Some("Ready".to_owned()),
        project: None,
        priority: 2,
        updated_at: "2026-10-20T10:00:00.000Z".to_owned(),
    };
    Organization {
        id: "org-a".to_owned(),
        name: "Acme".to_owned(),
        url_key: "acme".to_owned(),
        viewer: ("viewer".to_owned(), "Viewer".to_owned()),
        teams: vec![Team {
            id: "team-a".to_owned(),
            key: "ENG".to_owned(),
            name: "Engineering".to_owned(),
        }],
        issues: (1..=issues).map(issue).collect(),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn an_unknown_forge_starts_linear_work_and_fails_the_run() {
    let linear = format!("{PICKUP}[linear]\nteams = [\"ENG\"]\n");
    let signed_out = "echo 'To get started with GitHub CLI, run: gh auth login' >&2; exit 4";
    for gh in [None, Some(signed_out), Some(NO_GITHUB_HOST)] {
        let fake = FakeLinear::start().await.unwrap();
        fake.seed(linear_with(1));
        let endpoints = fake.endpoints();
        let fixture = picking_with(&linear, |mut config| {
            config.integrations.linear = Some(endpoints);
            config
        })
        .await;
        sign_in(&fixture.shared, &fake, "org-a").await;
        fixture.enable_declared("build").await;
        origin_at(&fixture, "", "https://git.example.org/o/r.git");
        match gh {
            Some(body) => gh_answers(&fixture, body),
            None => std::fs::remove_file(fixture.temp.path().join("bin/gh")).unwrap(),
        }

        let (run, report) = run_enabled(&fixture).await;

        assert_eq!(run.outcome, RunOutcome::Failed, "{gh:?}");
        assert_eq!(
            run.reason.as_deref(),
            Some("couldn't identify the repository's forge"),
            "{gh:?}"
        );
        assert_eq!(report.started.len(), 1, "{gh:?} {report:?}");
        assert_eq!(report.notices, [PickupNotice::ForgeUnknown], "{gh:?}");
        let status = fixture.view("build").await.pickup.unwrap();
        assert!(
            status.notices.contains(&PickupNotice::ForgeUnknown),
            "{status:?}"
        );

        fake.seed(linear_with(0));
        fixture.run_now("build").await.unwrap();
        let (run, report) = ended(&fixture).await;
        assert_eq!(run.outcome, RunOutcome::Failed, "{gh:?}");
        assert_eq!(report.started, []);
        assert_eq!(report.notices, [PickupNotice::ForgeUnknown], "{gh:?}");

        fixture.merge(&format!("{linear}[git]\nforge = \"none\"\n"));
        fixture.enable_declared("build").await;
        fixture.run_now("build").await.unwrap();
        let (run, report) = ended(&fixture).await;
        assert_eq!(run.outcome, RunOutcome::Succeeded, "{:?}", run.reason);
        assert_eq!(
            report.notices,
            [PickupNotice::UnknownMarker {
                marker: "Ready".to_owned(),
                trackers: vec![IssueSource::Linear],
            }]
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_full_list_is_cut_though_a_row_of_it_is_left_out() {
    let fixture = picking(PICKUP).await;
    let row = |number: u32| {
        let label = if number == 1 { "other" } else { "ready" };
        serde_json::json!({
            "number": number,
            "title": "One of many",
            "url": format!("https://github.com/o/r/issues/{number}"),
            "labels": [{"name": label}],
            "updatedAt": "2026-10-20T10:00:00Z",
            "author": {"login": "octocat"},
        })
    };
    std::fs::write(
        fixture.temp.path().join("gh/issues-o-r.json"),
        serde_json::Value::from((1..=1000).map(row).collect::<Vec<_>>()).to_string(),
    )
    .unwrap();
    std::fs::write(fixture.temp.path().join("gh/stale-labels"), "").unwrap();

    let (_, report) = run(&fixture).await;

    let tracker = IssueSource::Github;
    assert_eq!(report.notices, [PickupNotice::Truncated { tracker }]);
    assert_eq!(report.started.len(), 2);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_idle_sessions_issue_is_held_by_its_own_repository_and_its_own_blocks_marker() {
    let triage = PICKUP.replace("build", "triage").replace("Ready", "New");
    let fixture = picking(&format!("{PICKUP}{triage}")).await;
    ready(&fixture, &[(1, "One")]);
    run(&fixture).await;
    until_idle(&fixture).await;
    ready(&fixture, &[]);

    assert!(holds_an_issue(&fixture.shared).await);
    origin_at(&fixture, "", "https://github.com/o/other.git");
    assert!(holds_an_issue(&fixture.shared).await, "another remote");
    let config = fixture.users_checkout().join(".git/config");
    std::fs::write(&config, "[remote \"origin\n").unwrap();
    assert!(holds_an_issue(&fixture.shared).await, "an unreadable one");
    let refused = fixture.temp.path().join("gh/issue-o-r-1.fail");
    labelled(&fixture, 1, &[]);
    std::fs::write(&refused, "HTTP 502").unwrap();
    assert!(holds_an_issue(&fixture.shared).await, "GitHub can't tell");
    std::fs::remove_file(&refused).unwrap();

    labelled(&fixture, 1, &["new"]);
    assert!(
        !holds_an_issue(&fixture.shared).await,
        "it was handed to the other block"
    );
    let asked = asked(&fixture);
    assert!(
        asked.contains("issue view 1 --json") && !asked.contains("--repo o/r"),
        "{asked}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn settings_lists_the_labels_of_the_repository_a_run_reads() {
    let fixture = picking(PICKUP).await;
    let gh = fixture.temp.path().join("gh");
    std::fs::write(gh.join("labels-o-r.json"), r#"[{"name":"fork"}]"#).unwrap();
    std::fs::write(gh.join("labels-o-upstream.json"), r#"[{"name":"parent"}]"#).unwrap();
    let upstream = "https://github.com/o/upstream.git";
    fixture.enable_declared("build").await;

    for (flag, remote, repo, label) in [
        (true, false, "o/r", "fork"),
        (false, true, "o/r", "fork"),
        (true, true, "o/upstream", "parent"),
    ] {
        if remote && !flag {
            git(
                &fixture.users_checkout(),
                &["remote", "add", "upstream", upstream],
            );
        }
        fixture.merge(&format!("{PICKUP}[git]\nshow_upstream_issues = {flag}\n"));
        fixture.enable_declared("build").await;
        std::fs::remove_file(gh.join("log")).unwrap_or_default();
        fixture.run_now("build").await.unwrap();
        let (run, _) = ended(&fixture).await;

        assert_eq!(run.outcome, RunOutcome::Succeeded, "{:?}", run.reason);
        let asked = asked(&fixture);
        assert!(
            asked.contains(&format!("issue list --repo github.com/{repo} ")),
            "{asked}"
        );
        let of_the_host = format!("--repo github.com/{repo}");
        let mut lines = asked.lines();
        assert!(
            lines.any(|line| line.starts_with("label list ") && line.ends_with(&of_the_host)),
            "{asked}"
        );
        assert_eq!(labels(&fixture).await, [label]);
    }
}

/// Settings for a pickup whose repository `gh repo set-default` names.
fn following_the_default() -> String {
    format!("{PICKUP}[git]\nshow_upstream_issues = true\n")
}

/// Has `gh repo set-default --view` of `fixture` run `body`, a shell script that
/// finds the fake `gh`'s folder as `$state`; every other call is the fake's.
fn set_default_answers(fixture: &Fixture, body: &str) {
    let bin = fixture.temp.path().join("bin");
    std::fs::rename(bin.join("gh"), bin.join("gh-fake")).unwrap();
    script(
        &bin.join("gh"),
        &format!(
            "state=\"$(dirname \"$0\")/../gh\"\n\
             if [ \"$1 $2\" = \"repo set-default\" ]; then\n{body}\nexit 0\nfi\n\
             exec \"$(dirname \"$0\")/gh-fake\" \"$@\""
        ),
    );
}

/// The repository `name` as one that was read.
fn read(name: &str) -> PickupRepository {
    PickupRepository::Read {
        name: Some(name.to_owned()),
    }
}

/// The repository each Project of an Overview of `fixture` names.
async fn overviewed(fixture: &Fixture) -> Vec<Option<PickupRepository>> {
    match fixture.request(AutomationRequest::Overview).await {
        Ok(AutomationResponse::Overview { projects }) => {
            projects.into_iter().map(|list| list.repository).collect()
        }
        other => panic!("no overview: {other:?}"),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_refresh_whose_fetch_changes_the_declaration_pushes_the_repository_it_reads() {
    let fixture = picking("").await;
    fixture.merge(PICKUP);
    let (subscription, mut received) = subscriber(1, 1, 64);
    fixture.shared.live.hub.subscribe_summaries(subscription);

    fixture.refresh().await;
    fixture.shared.live.hub.flush();

    let pushed = updates(&mut received)
        .into_iter()
        .filter_map(|update| match update {
            Update::Automation(AutomationUpdate::Changed(list)) => Some(list),
            _ => None,
        })
        .next_back()
        .expect("the refresh pushes a list");
    assert_eq!(pushed.repository, Some(read("github.com/o/r")));
}

#[tokio::test(flavor = "multi_thread")]
async fn an_overview_names_every_projects_repository_at_once() {
    let fixture = picking(&following_the_default()).await;
    std::fs::write(fixture.temp.path().join("gh/default-repo"), "o/r").unwrap();
    let second = fixture.add_project("two", &following_the_default()).await;
    for project in [fixture.project, second] {
        let refresh = AutomationRequest::Refresh { project };
        fixture.request(refresh).await.unwrap();
    }
    set_default_answers(
        &fixture,
        "touch \"$state/asked-$(basename \"$PWD\")\"\n\
         n=0\n\
         while [ \"$(ls \"$state\"/asked-* | wc -l)\" -lt 2 ]; do\n\
             n=$((n+1)); [ $n -gt 600 ] && exit 1; sleep 0.05\n\
         done\n\
         echo o/r",
    );

    let named = overviewed(&fixture).await;

    assert_eq!(
        named,
        [Some(read("github.com/o/r")), Some(read("github.com/o/r"))]
    );
}

/// A Project that picks from its repository, whose Overview waits half a
/// second for `gh` to name it.
async fn picking_with_little_patience() -> Fixture {
    picking_with(&following_the_default(), |config| Config {
        survey_patience: Duration::from_millis(500),
        ..config
    })
    .await
}

/// The Overview of a Project whose repository `gh` doesn't name in time, which
/// was named before that when `read_before`.
async fn overviewed_late(read_before: bool) -> Vec<Option<PickupRepository>> {
    let fixture = picking_with_little_patience().await;
    std::fs::write(fixture.temp.path().join("gh/default-repo"), "o/r").unwrap();
    if read_before {
        fixture.refresh().await;
    } else {
        fetch::refresh(&fixture.shared, fixture.project)
            .await
            .unwrap();
    }
    set_default_answers(&fixture, "exec sleep 60");
    overviewed(&fixture).await
}

#[tokio::test(flavor = "multi_thread")]
async fn an_overview_calls_a_repository_it_never_read_and_cannot_name_in_time_unknown() {
    let why = PickupNotice::ForgeUnknown;
    assert_eq!(
        overviewed_late(false).await,
        [Some(PickupRepository::Unknown { why })]
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn an_overview_keeps_the_repository_it_read_when_the_next_lookup_is_late() {
    assert_eq!(overviewed_late(true).await, [Some(read("github.com/o/r"))]);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_overview_keeps_why_it_could_not_read_the_repository_when_the_next_lookup_is_late() {
    let fixture = picking_with_little_patience().await;
    set_default_answers(&fixture, "[ -e \"$state/late\" ] && exec sleep 60\nexit 1");
    fixture.refresh().await;
    std::fs::write(fixture.temp.path().join("gh/late"), "").unwrap();

    let why = PickupNotice::Unread {
        tracker: IssueSource::Github,
        problem: SourceProblem::GhFailed,
    };
    assert_eq!(
        overviewed(&fixture).await,
        [Some(PickupRepository::Unknown { why })]
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_run_that_read_the_old_repository_leaves_a_newer_approval_alone() {
    let fixture = picking(&following_the_default()).await;
    let gh = fixture.temp.path().join("gh");
    std::fs::write(gh.join("default-repo"), "o/old").unwrap();
    fixture.enable_declared("build").await;
    set_default_answers(
        &fixture,
        "if mkdir \"$state/waiting\" 2>/dev/null; then\n\
             while [ ! -e \"$state/go\" ]; do sleep 0.05; done; echo o/old\n\
         else\n\
             echo o/new\n\
         fi",
    );
    fixture.run_now("build").await.unwrap();
    let deadline = Instant::now() + PATIENCE;
    while !gh.join("waiting").exists() {
        assert!(Instant::now() < deadline, "the run never asked");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }

    fixture.enable_declared("build").await;
    std::fs::write(gh.join("go"), "").unwrap();
    let (run, _) = ended(&fixture).await;

    let kept = fixture.shared.automations.repository(fixture.project);
    assert_eq!(kept, Some(read("github.com/o/new")));
    assert_eq!(run.outcome, RunOutcome::Cancelled, "{:?}", run.reason);
    assert_eq!(fixture.view("build").await.state, AutomationState::On);
}
