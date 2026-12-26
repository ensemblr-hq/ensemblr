//! ADR 0250's security rules, end to end against the fake remote: off until
//! the user turns it on, a changed command turns itself off, only merged
//! settings run, and Run now runs only an enabled, unchanged automation.

use ensemblr_core::automation::declaration::Action;
use ensemblr_core::automation::state::AutomationState;
use ensemblr_protocol::{
    AutomationFailure, NewWorkspace, Request, Response, RunOutcome, SourceRequest,
};

use super::fixture::{Fixture, MINUTE, T0, git, name, settings};
use crate::ops;

#[tokio::test]
async fn off_until_the_user_turns_it_on() {
    let fixture = Fixture::new(&settings(&[("job", "1m", "echo hello", "30s")])).await;
    fixture.refresh().await;

    fixture.tick(T0 + 100 * MINUTE).await;

    assert_eq!(fixture.view("job").await.state, AutomationState::Off);
    assert_eq!(fixture.runs("job"), 0);
}

#[tokio::test]
async fn a_changed_command_turns_itself_off() {
    let fixture = Fixture::new(&settings(&[("job", "1m", "echo one", "30s")])).await;
    fixture.enable_declared("job").await;

    fixture.merge(&settings(&[("job", "2m", "echo one", "45s")]));
    fixture.tick(T0 + MINUTE + 1_000).await;
    assert_eq!(fixture.runs("job"), 0);
    fixture.tick(T0 + 2 * MINUTE + 1_000).await;
    let run = fixture.wait_ended("job").await;
    let kept_on = fixture.view("job").await;

    assert_eq!(run.outcome, RunOutcome::Succeeded);
    assert_eq!(kept_on.state, AutomationState::On);
    assert!(matches!(
        &kept_on.action,
        Action::Command { timeout, .. } if timeout.to_string() == "45s"
    ));

    fixture.merge(&settings(&[("job", "2m", "echo two", "45s")]));
    fixture.tick(T0 + 5 * MINUTE).await;

    assert_eq!(fixture.runs("job"), 1);
    assert_eq!(fixture.view("job").await.state, AutomationState::Changed);

    fixture.enable_declared("job").await;
    assert_eq!(fixture.view("job").await.state, AutomationState::On);
}

#[tokio::test]
async fn only_merged_settings_run() {
    let fixture = Fixture::new(&settings(&[("job", "1m", "echo merged-command", "30s")])).await;
    fixture.enable_declared("job").await;
    let evil = settings(&[("job", "1m", "echo evil-command", "30s")]);
    let users = fixture.users_checkout();
    std::fs::write(users.join(".ensemblr/settings.toml"), &evil).unwrap();
    git(
        &users,
        &["commit", "--quiet", "--all", "--message", "unpushed"],
    );
    std::fs::write(
        users.join(".ensemblr/settings.toml"),
        evil.replace("evil", "worse"),
    )
    .unwrap();
    let worktree = agent_workspace(&fixture).await;
    std::fs::write(
        worktree.join(".ensemblr/settings.toml"),
        evil.replace("evil", "agent"),
    )
    .unwrap();

    fixture.tick(T0 + MINUTE + 1_000).await;
    fixture.wait_ended("job").await;
    let log = fixture.log_text("job").await;

    assert!(log.contains("merged-command"), "{log}");
    for forbidden in ["evil", "worse", "agent"] {
        assert!(!log.contains(forbidden), "{log}");
    }
    assert_eq!(
        git(&fixture.checkout(), &["rev-parse", "HEAD"]),
        git(&fixture.remote(), &["rev-parse", "main"])
    );
}

/// A Workspace of the Project, which an agent could have edited: its live
/// worktree.
async fn agent_workspace(fixture: &Fixture) -> std::path::PathBuf {
    let created = ops::handle(
        &fixture.shared,
        Request::CreateWorkspace(NewWorkspace {
            id: None,
            project: fixture.project,
            source: SourceRequest::DefaultBranch,
            base: None,
            name: Some("agent-edit".to_owned()),
            prompt: None,
        }),
    )
    .await;
    let Ok(Response::Workspace { summary, .. }) = created else {
        panic!("{created:?}");
    };
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while crate::workspaces::live_worktree(&fixture.shared, summary.id).is_err()
        && std::time::Instant::now() < deadline
    {
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    crate::workspaces::live_worktree(&fixture.shared, summary.id).unwrap()
}

#[tokio::test]
async fn run_now_runs_only_an_enabled_unchanged_automation() {
    let fixture = Fixture::new(&settings(&[("job", "1m", "sleep 3", "30s")])).await;
    fixture.refresh().await;

    assert_eq!(
        fixture.run_now("job").await.unwrap_err(),
        AutomationFailure::Off {
            automation: name("job")
        }
    );
    assert_eq!(
        fixture.run_now("missing").await.unwrap_err(),
        AutomationFailure::Unknown {
            automation: name("missing")
        }
    );

    fixture.enable_declared("job").await;
    assert!(fixture.run_now("job").await.is_ok());
    assert_eq!(
        fixture.run_now("job").await.unwrap_err(),
        AutomationFailure::Busy {
            running: name("job")
        }
    );
    fixture.wait_ended("job").await;

    fixture.merge(&settings(&[("job", "1m", "sleep 4", "30s")]));
    fixture.refresh().await;
    assert_eq!(
        fixture.run_now("job").await.unwrap_err(),
        AutomationFailure::Changed {
            automation: name("job")
        }
    );
    assert_eq!(fixture.runs("job"), 1);
}

#[tokio::test]
async fn a_settings_file_merged_as_a_symbolic_link_is_refused_and_declares_nothing() {
    let fixture = Fixture::new(&settings(&[("job", "1m", "echo hello", "30s")])).await;
    fixture.enable_declared("job").await;
    let seed = fixture.temp.path().join("seed");
    let file = seed.join(".ensemblr/settings.toml");
    std::fs::rename(&file, seed.join("elsewhere.toml")).unwrap();
    std::os::unix::fs::symlink("../elsewhere.toml", &file).unwrap();
    git(&seed, &["add", "--all"]);
    git(&seed, &["commit", "--quiet", "--message", "link"]);
    git(&seed, &["push", "--quiet", "origin", "main"]);

    let list = fixture.refresh().await;

    assert!(
        list.fetch_error
            .as_deref()
            .is_some_and(|error| error.contains("regular file")),
        "{:?}",
        list.fetch_error
    );
    fixture.tick(T0 + MINUTE + 1_000).await;
    assert_eq!(
        fixture.latest("job").unwrap().outcome,
        RunOutcome::FetchFailed
    );
}
