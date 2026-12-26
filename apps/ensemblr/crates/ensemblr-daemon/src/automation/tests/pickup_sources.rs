//! Which repository a pickup reads (ADR 0275): the one the verified settings
//! name, identified as any forge call identifies it, and never "no issues"
//! when it couldn't be told.

use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;

use ensemblr_core::integrations::IssueSource;
use ensemblr_protocol::{AutomationResponse, PickupNotice, Response, RunOutcome, SourceProblem};

use super::fixture::{Fixture, git};
use super::pickup::{PICKUP, ended, picking, picking_with, playing, ready, run};
use crate::automation::pickup::{active, holds_an_issue};
use crate::config::Config;
use crate::workspaces;

/// A script whose Session stays at work for as long as any test runs.
const BUSY: &str = r#"{"step":"pause","ms":600000000}"#;

/// Writes `body` as the shell script at `path`.
fn script(path: &Path, body: &str) {
    std::fs::write(path, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

/// Points the Project's `origin` at `git@work:o/r.git`, an SSH alias git
/// reaches the fake remote through.
fn on_an_alias(fixture: &Fixture) {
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
    on_an_alias(&fixture);
    script(
        &fixture.temp.path().join("gh/more"),
        "echo 'HTTP 502' >&2; exit 1",
    );
    ready(&fixture, &[(1, "One")]);

    let (run, report) = run(&fixture).await;

    assert_eq!(run.outcome, RunOutcome::Failed);
    assert_eq!(report.started, []);
    assert_eq!(
        report.notices,
        [PickupNotice::Unread {
            tracker: IssueSource::Github,
            problem: SourceProblem::GhFailed,
        }]
    );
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

    let (_, report) = run(&fixture).await;

    let tracker = IssueSource::Github;
    assert_eq!(report.notices, [PickupNotice::Truncated { tracker }]);
    assert_eq!(report.started.len(), 2);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_remote_that_cannot_be_read_keeps_the_hold() {
    let fixture = picking_with(PICKUP, |config| Config {
        fake: Some(playing(BUSY)),
        ..config
    })
    .await;
    ready(&fixture, &[(1, "One")]);
    run(&fixture).await;
    assert_eq!(active(&fixture.shared, fixture.project).len(), 1);
    ready(&fixture, &[]);
    let config = fixture.users_checkout().join(".git/config");
    let kept = std::fs::read(&config).unwrap();
    std::fs::write(&config, "[remote \"origin\n").unwrap();

    assert!(holds_an_issue(&fixture.shared).await);

    std::fs::write(&config, kept).unwrap();
    assert!(!holds_an_issue(&fixture.shared).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn settings_lists_the_labels_of_the_repository_a_run_reads() {
    let fixture = picking(PICKUP).await;
    let gh = fixture.temp.path().join("gh");
    std::fs::write(gh.join("labels-o-r.json"), r#"[{"name":"fork"}]"#).unwrap();
    std::fs::write(gh.join("labels-o-upstream.json"), r#"[{"name":"parent"}]"#).unwrap();
    let upstream = "https://github.com/o/upstream.git";
    git(
        &fixture.users_checkout(),
        &["remote", "add", "upstream", upstream],
    );
    fixture.enable_declared("build").await;

    for (flag, repo, label) in [(false, "o/r", "fork"), (true, "o/upstream", "parent")] {
        fixture.merge(&format!("{PICKUP}[git]\nshow_upstream_issues = {flag}\n"));
        fixture.refresh().await;
        std::fs::remove_file(gh.join("log")).unwrap_or_default();
        fixture.run_now("build").await.unwrap();
        let (run, _) = ended(&fixture).await;

        assert_eq!(run.outcome, RunOutcome::Succeeded, "{:?}", run.reason);
        let asked = asked(&fixture);
        assert!(
            asked.contains(&format!("issue list --repo {repo} ")),
            "{asked}"
        );
        assert_eq!(labels(&fixture).await, [label]);
    }
}
