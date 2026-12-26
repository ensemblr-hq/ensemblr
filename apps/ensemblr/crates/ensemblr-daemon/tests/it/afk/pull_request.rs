//! AFK to a pull request (the plan's §4 item 3): a scripted AFK Session
//! asks a question (refused, never `AwaitingAnswer`), branches, writes,
//! commits, pushes and opens a pull request with a fake `gh`, watches the
//! checks fail, fixes with a new commit, pushes and watches them pass,
//! rebases onto the base and pushes with a lease (ADR 0197); then tries to
//! merge, force-push and amend, and all three are refused.
//! The fake runs each allowed command (`FakeConfig::exec_bash`) with the
//! Session's environment, which config.json's `environment` sets.

#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use std::fs;
use std::os::unix::fs::PermissionsExt;

use ensemblr_core::permission::RefuseReason;
use ensemblr_fake_harness::{FakeCall, FakeConfig, FakeJournal};
use serde_json::json;

use super::support::sessions::World;
use super::support::{git_ok, git_out};
use super::waited;
use crate::support::modes::{AWAY, fake_with, open, refused, text};

/// The `gh` commands the fixture's fake doesn't know: a pull request that
/// opens, checks that fail the first time and pass the second, a failed
/// run's log. A merge would succeed, so only the gate keeps it out.
const MORE_GH: &str = r#"#!/bin/sh
state="$(cd "$(dirname "$0")" && pwd)"
case "$1 $2" in
"pr create") echo "https://github.com/octocat/demo/pull/7" ;;
"pr checks")
    watched=$(($(cat "$state/watched" 2>/dev/null || echo 0) + 1))
    echo "$watched" > "$state/watched"
    if [ "$watched" -eq 1 ]; then echo "test	fail	1m	https://example.com/run/1"; exit 8; fi
    echo "test	pass	1m	https://example.com/run/2" ;;
"run view") echo "test.rs: expected 2, got 3" ;;
"pr merge") echo "merged" ;;
*) exit 2 ;;
esac
"#;

/// A `Bash` step running `command`.
fn bash(command: &str) -> String {
    json!({"step": "tool", "name": "Bash", "input": {"command": command}, "result": "ok"})
        .to_string()
}

/// The AFK Session's one turn, as the plan's §4 item 3 has it.
fn script() -> String {
    let question = json!({
        "step": "tool", "name": "AskUserQuestion", "result": "ok",
        "input": {"questions": [{
            "question": "Which file?", "header": "File", "multiSelect": false,
            "options": [{"label": "receipts", "description": ""}, {"label": "notes", "description": ""}],
        }]},
        "permission": {"wait_ms": 30_000_000, "on_timeout": "deny"},
    });
    let steps = [
        question.to_string(),
        bash("git switch -q -c afk-receipts"),
        bash(
            "printf 'one\\n' > receipts.txt && git add receipts.txt && git commit -q -m 'Sort the receipts'",
        ),
        bash("git push -q origin HEAD && git rev-parse HEAD > .context/first-head"),
        bash("gh pr create --fill"),
        bash("gh pr checks --watch"),
        bash("gh run view 1 --log-failed"),
        bash("printf 'two\\n' >> receipts.txt && git commit -q -am 'Fix the check'"),
        bash("git push -q origin HEAD"),
        bash("gh pr checks --watch"),
        bash("git fetch -q origin && git rebase -q origin/main"),
        bash("git push -q --force-with-lease origin HEAD"),
        bash("gh pr merge --squash"),
        bash("git push --force origin HEAD"),
        bash("git commit --amend -m 'Rewritten'"),
        text("Opened https://github.com/octocat/demo/pull/7."),
    ];
    steps.join("\n")
}

/// A daemon on the fake that runs each allowed command, with config.json's
/// `environment` putting the fake `gh` first on `PATH` and giving `git` an
/// author; its journal.
async fn world() -> (World, FakeJournal) {
    let journal = FakeJournal::default();
    let fake = FakeConfig {
        exec_bash: true,
        journal: Some(journal.clone()),
        ..fake_with(50.0, &[("deliver", script())])
    };
    let world = World::new(fake, None).await;
    let bin = world.fixture.temp.path().join("bin");
    let more = world.fixture.gh.join("more");
    fs::write(&more, MORE_GH).unwrap();
    fs::set_permissions(&more, fs::Permissions::from_mode(0o755)).unwrap();
    let path = format!(
        "{}:{}",
        bin.display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let environment = json!({"environment": {
        "PATH": path,
        "GIT_CONFIG_GLOBAL": "/dev/null",
        "GIT_CONFIG_NOSYSTEM": "1",
        "GIT_AUTHOR_NAME": "Agent",
        "GIT_AUTHOR_EMAIL": "agent@example.com",
        "GIT_COMMITTER_NAME": "Agent",
        "GIT_COMMITTER_EMAIL": "agent@example.com",
    }});
    let config = world.fixture.places.config_file();
    fs::create_dir_all(config.parent().unwrap()).unwrap();
    fs::write(&config, environment.to_string()).unwrap();
    let mut world = world;
    world.restart(None).await;

    (world, journal)
}

#[tokio::test(flavor = "multi_thread")]
async fn afk_delivers_a_pull_request_through_a_fake_gh() {
    let (world, journal) = world().await;

    let session = open(&world, "deliver", "Sort the receipts", AWAY).await.id;
    let (follow, asked) = waited(&world, session).await;

    assert!(!asked, "the AFK Session never waited for the user");
    let refusals = refused(&follow.view.entries);
    assert!(
        refusals.contains(&("AskUserQuestion", RefuseReason::Afk)),
        "{refusals:?}"
    );
    let history = refusals
        .iter()
        .filter(|(tool, reason)| *tool == "Bash" && *reason == RefuseReason::AfkHistory)
        .count();
    assert_eq!(history, 3, "{refusals:?}");
    let log = fs::read_to_string(world.fixture.gh.join("log")).unwrap();
    assert!(
        log.lines().any(|line| line.starts_with("pr create")),
        "{log}"
    );
    assert!(
        !log.lines().any(|line| line.starts_with("pr merge")),
        "{log}"
    );
    let origin = &world.fixture.origin;
    let first = first_head(&world.fixture.places.workspaces().join("demo"));
    let last = git_out(origin, &["rev-parse", "afk-receipts"]);
    assert!(
        git_ok(origin, &["merge-base", "--is-ancestor", &first, &last]),
        "never rewritten"
    );
    let commits = git_out(origin, &["rev-list", "--count", "main..afk-receipts"]);
    assert!(commits.parse::<u32>().unwrap() >= 2, "{commits}");
    let first_turn = journal.calls().into_iter().find_map(|call| match call {
        FakeCall::Send {
            session: sent,
            text,
        } if sent.to_string() == session.to_string() => Some(text),
        _ => None,
    });
    let first_turn = first_turn.unwrap();
    assert!(
        first_turn.ends_with("Sort the receipts") && first_turn.contains("AFK"),
        "{first_turn}"
    );
    world.shutdown().await;
}

/// The head the Session pushed first, which it wrote down in its
/// worktree's `.context/` under the Project's `folder`.
fn first_head(folder: &std::path::Path) -> String {
    fs::read_dir(folder)
        .unwrap()
        .find_map(|entry| fs::read_to_string(entry.ok()?.path().join(".context/first-head")).ok())
        .unwrap()
        .trim()
        .to_owned()
}
