//! One start of a pickup step by step (ADR 0275): what lands between its
//! steps, what fails in them, and what of the checkout they never read.

use std::os::unix::fs::PermissionsExt as _;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use ensemblr_core::{ProjectId, Source, WorkspaceId};
use ensemblr_fake_harness::{FakeCall, FakeJournal};
use ensemblr_protocol::{
    AutomationRequest, LeftOutReason, NewWorkspace, PickedUpState, PickupReport, Request, Response,
    RunOutcome, SourceRequest, StartProblem,
};

use super::fixture::{Fixture, git, name};
use super::pickup::{
    PICKUP, enable_in, ended, from_issues, on_github, pause_at, picking, picking_with, playing,
    ready, run, wait_ended_in,
};
use crate::PATIENCE;
use crate::automation::pickup::{active, holds_an_issue};
use crate::automation::store;
use crate::config::Config;
use crate::fleet::runner;
use crate::ops;
use crate::workspaces::pause::PauseAt;

/// The live Workspaces of `project` made from an issue.
fn of_project(fixture: &Fixture, project: ProjectId) -> Vec<WorkspaceId> {
    let records = fixture.shared.state.records();
    records
        .workspaces
        .values()
        .map(|entry| &entry.workspace)
        .filter(|workspace| workspace.project == project)
        .filter(|workspace| matches!(workspace.source, Source::Issue { .. }))
        .map(|workspace| workspace.id)
        .collect()
}

/// The folder of the Workspace `id`.
fn folder(fixture: &Fixture, id: WorkspaceId) -> PathBuf {
    let records = fixture.shared.state.records();
    records.workspaces[&id].place.path.clone()
}

/// The path of a git that refuses to rename a branch, quoting it as git does,
/// written into the folder `gh` is in.
fn git_that_renames_nothing(config: &Config) -> PathBuf {
    let program = config.gh.with_file_name("git-no-rename");
    let script = "#!/bin/sh\nif [ \"$1 $2\" = 'branch -m' ]; then\n  \
                  echo \"fatal: cannot lock ref 'refs/heads/$5'\" >&2\n  exit 128\nfi\nexec git \"$@\"\n";
    std::fs::write(&program, script).unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    program
}

#[tokio::test]
async fn a_failed_rename_logs_nothing_of_the_title() {
    let (log, _logging) = super::pickup::logging();
    let fixture = picking_with(PICKUP, |config| Config {
        git: git_that_renames_nothing(&config),
        ..config
    })
    .await;
    ready(&fixture, &[(7, "Confidential"), (8, "Rotate leaked token")]);

    let (run, report) = run(&fixture).await;

    assert_eq!(run.outcome, RunOutcome::Succeeded);
    assert_eq!(report.started.len(), 2);
    let logged = log.text().to_lowercase();
    assert!(logged.contains("cannot lock ref"), "{logged}");
    let recorded = serde_json::to_string(&run).unwrap().to_lowercase();
    for text in [logged, recorded] {
        assert!(!text.contains("confidential"), "{text}");
        assert!(!text.contains("leaked"), "{text}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_workspace_and_its_first_message_are_named_after_the_issues_number() {
    let journal = FakeJournal::default();
    let kept = journal.clone();
    let fixture = picking_with(PICKUP, move |config| {
        let fake = playing(super::pickup::DONE);
        Config {
            fake: Some(ensemblr_fake_harness::FakeConfig {
                journal: Some(kept),
                ..fake
            }),
            ..config
        }
    })
    .await;
    ready(&fixture, &[(7, "Rotate leaked token")]);

    let (_, report) = run(&fixture).await;

    let picked = &report.started[0];
    super::pickup::wait_until_sent(&fixture, picked.session).await;
    let workspace = {
        let records = fixture.shared.state.records();
        records.workspaces[&picked.workspace].workspace.clone()
    };
    assert_eq!(workspace.name.as_str(), "7");
    assert!(workspace.branch.as_str().ends_with('7'), "{workspace:?}");
    for call in journal.calls() {
        if let FakeCall::Send { text, .. } = call {
            assert!(!text.to_lowercase().contains("leaked"), "{text}");
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_turn_off_after_the_workspace_is_recorded_fails_the_run() {
    let fixture = picking(PICKUP).await;
    ready(&fixture, &[(1, "One"), (2, "Two")]);
    fixture.enable_declared("build").await;
    let held = pause_at(&fixture, PauseAt::AfterRecord);
    fixture.run_now("build").await.unwrap();
    held.reached.notified().await;

    store::disable(
        &mut fixture.shared.state.store(),
        fixture.project,
        name("build"),
    )
    .unwrap();
    held.resume.notify_one();
    let (run, report) = ended(&fixture).await;

    assert_eq!(run.outcome, RunOutcome::Failed);
    assert_eq!(
        run.reason.as_deref(),
        Some("a Workspace was left without its Session")
    );
    assert_eq!(report.started.len(), 1);
    let why = StartProblem::Interrupted;
    assert_eq!(report.started[0].state, PickedUpState::NotStarted { why });
}

/// A lock lost after Workspace creation is waited for before retrying its Session.
#[tokio::test]
async fn a_busy_change_lock_under_the_session_is_waited_for() {
    let (log, _logging) = super::pickup::logging();
    let fixture = picking(PICKUP).await;
    ready(&fixture, &[(1, "One")]);
    fixture.enable_declared("build").await;
    let held = pause_at(&fixture, PauseAt::BeforeSession);
    fixture.run_now("build").await.unwrap();
    held.reached.notified().await;

    let shared = &fixture.shared;
    let change = runner::still(shared, runner::membership(shared))
        .await
        .unwrap();
    held.resume.notify_one();
    let deadline = Instant::now() + PATIENCE;
    while !log.text().contains("trying again") {
        assert!(Instant::now() < deadline, "the lock was never found busy");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    drop(change);
    let (run, report) = ended(&fixture).await;

    assert_eq!(run.outcome, RunOutcome::Succeeded, "{:?}", run.reason);
    assert_eq!(report.started[0].state, PickedUpState::Started);
}

/// A pickup retries its own issue when its previous Workspace has no Session.
#[tokio::test(flavor = "multi_thread")]
async fn a_start_left_without_its_session_is_made_again_by_the_next_run() {
    let fixture = picking(PICKUP).await;
    ready(&fixture, &[(1, "One")]);
    fixture.enable_declared("build").await;
    let held = pause_at(&fixture, PauseAt::AfterRecord);
    fixture.run_now("build").await.unwrap();
    held.reached.notified().await;
    store::disable(
        &mut fixture.shared.state.store(),
        fixture.project,
        name("build"),
    )
    .unwrap();
    held.resume.notify_one();
    let (_, stranded) = ended(&fixture).await;

    fixture.enable_declared("build").await;
    fixture.run_now("build").await.unwrap();
    let (run, report) = ended(&fixture).await;

    assert_eq!(run.outcome, RunOutcome::Succeeded, "{:?}", run.reason);
    assert_eq!(report.started[0].state, PickedUpState::Started);
    assert_ne!(report.started[0].workspace, stranded.started[0].workspace);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_holder_that_cannot_be_read_makes_nothing_and_ends_the_run() {
    let fixture = picking(PICKUP).await;
    run(&fixture).await;
    let earlier = fixture.latest("build").unwrap().id.to_string();
    ready(&fixture, &[(1, "One"), (2, "Two")]);
    let held = pause_at(&fixture, PauseAt::AfterMake);
    fixture.run_now("build").await.unwrap();
    held.reached.notified().await;

    fixture
        .shared
        .state
        .store()
        .local(|sql| {
            sql.execute(
                "UPDATE automation_pickup_runs SET report = CAST(x'ff' AS TEXT) WHERE run = ?1",
                [earlier],
            )?;
            Ok(())
        })
        .unwrap();
    held.resume.notify_one();
    let (run, report) = ended(&fixture).await;

    assert_eq!(run.outcome, RunOutcome::Failed);
    let reason = "the automation's store couldn't be read or written";
    assert_eq!(run.reason.as_deref(), Some(reason));
    assert_eq!(report.started, []);
    assert_eq!(from_issues(&fixture), []);
    let worktrees = git(&fixture.users_checkout(), &["worktree", "list"]);
    assert_eq!(worktrees.lines().count(), 2, "{worktrees}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_limit_that_cannot_be_read_starts_nothing() {
    let fixture = picking(PICKUP).await;
    ready(&fixture, &[(1, "One")]);
    fixture
        .shared
        .state
        .store()
        .local(|sql| crate::store::put_local_setting(sql, "automations.limit", Some("lots")))
        .unwrap();

    let (run, report) = run(&fixture).await;

    assert_eq!(run.outcome, RunOutcome::Failed);
    assert_eq!(report.started, []);
    assert_eq!(from_issues(&fixture), []);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_slow_harness_holds_up_its_own_project_only() {
    let fixture = picking(PICKUP).await;
    let other = fixture.add_project("b", PICKUP).await;
    on_github(&fixture, "b");
    ready(&fixture, &[(1, "One"), (2, "Two")]);
    fixture.enable_declared("build").await;
    enable_in(&fixture, other).await;
    let held = pause_at(&fixture, PauseAt::BeforeHarness);
    fixture.run_now("build").await.unwrap();
    held.reached.notified().await;

    let turn = tokio::time::timeout(PATIENCE, runner::turn(&fixture.shared, None));
    drop(turn.await.expect("a move can go on").unwrap());
    assert_eq!(active(&fixture.shared, fixture.project).len(), 1);
    assert!(holds_an_issue(&fixture.shared, None).await);
    let run_now = AutomationRequest::RunNow {
        project: other,
        automation: name("build"),
    };
    fixture.request(run_now).await.unwrap();
    wait_ended_in(&fixture, other).await;

    assert_eq!(of_project(&fixture, other).len(), 1);
    assert_eq!(of_project(&fixture, fixture.project).len(), 1);
    held.resume.notify_one();
    let (run, report) = ended(&fixture).await;
    assert_eq!(run.outcome, RunOutcome::Succeeded, "{:?}", run.reason);
    assert_eq!(report.started.len(), 1, "{report:?}");
}

/// Makes a Workspace of issue 1 of the Project by hand, as the app asks: `gh`
/// answers for it whatever the repository is called.
pub(super) async fn by_hand(fixture: &Fixture) -> WorkspaceId {
    let gh = fixture.temp.path().join("gh");
    std::fs::copy(gh.join("issue-o-r-1.json"), gh.join("issue-1.json")).unwrap();
    let request = Request::CreateWorkspace(NewWorkspace {
        id: None,
        project: fixture.project,
        source: SourceRequest::Issue {
            repo: None,
            number: 1,
            assigned_ok: false,
            id: None,
        },
        base: None,
        name: None,
        prompt: None,
    });
    match ops::handle(&fixture.shared, request).await {
        Ok(Response::Workspace { summary, .. }) => summary.id,
        other => panic!("no Workspace: {other:?}"),
    }
}

/// Whether `report` left its one issue to `workspace`.
fn left_to(report: &PickupReport, workspace: WorkspaceId) -> bool {
    report.started.is_empty()
        && report.left_out.len() == 1
        && report.left_out[0].reason == LeftOutReason::Taken { workspace }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_pickup_gives_way_to_a_workspace_the_user_makes_meanwhile() {
    let fixture = picking(PICKUP).await;
    ready(&fixture, &[(1, "One")]);
    fixture.enable_declared("build").await;
    let held = pause_at(&fixture, PauseAt::AfterMake);
    fixture.run_now("build").await.unwrap();
    held.reached.notified().await;

    let made = by_hand(&fixture).await;
    held.resume.notify_one();
    let (run, report) = ended(&fixture).await;

    assert_eq!(run.outcome, RunOutcome::Succeeded, "{:?}", run.reason);
    assert!(left_to(&report, made), "{report:?}");
    assert_eq!(from_issues(&fixture), [made]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_workspace_the_user_asked_for_is_made_beside_a_pickups_and_starts_no_second_session() {
    let fixture = picking(PICKUP).await;
    ready(&fixture, &[(1, "One")]);
    fixture.enable_declared("build").await;
    let held = pause_at(&fixture, PauseAt::AfterMake);
    let run_the_pickup = async {
        held.reached.notified().await;
        fixture.run_now("build").await.unwrap();
        let (_, report) = ended(&fixture).await;
        held.resume.notify_one();
        report
    };

    let (made, report) = tokio::join!(by_hand(&fixture), run_the_pickup);

    let picked = report.started[0].workspace;
    let mut both = from_issues(&fixture);
    both.sort_unstable();
    let mut expected = [made, picked];
    expected.sort_unstable();
    assert_eq!(both, expected);
    fixture.run_now("build").await.unwrap();
    let (_, again) = ended(&fixture).await;
    assert_eq!(again.started, []);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_unmerged_remote_or_base_branch_changes_no_workspace() {
    let settings = format!("{PICKUP}[linear]\nteams = [\"ENG\"]\n");
    let fixture = picking(&settings).await;
    ready(&fixture, &[(1, "One")]);
    fixture.enable_declared("build").await;
    let merged = git(&fixture.remote(), &["rev-parse", "main"]);
    let clone = fixture.users_checkout();
    git(&clone, &["checkout", "--quiet", "-b", "side"]);
    std::fs::write(clone.join("side.txt"), "side").unwrap();
    git(&clone, &["add", "side.txt"]);
    git(&clone, &["commit", "--quiet", "--message", "side"]);
    let other = fixture.temp.path().join("other.git");
    git(
        fixture.temp.path(),
        &["clone", "--quiet", "--bare", "repo", "other.git"],
    );
    git(&clone, &["remote", "add", "other", other.to_str().unwrap()]);
    git(&clone, &["fetch", "--quiet", "other"]);
    std::fs::write(
        clone.join(".ensemblr/settings.toml"),
        "[git]\nremote_origin = \"other\"\nbranch_from = \"side\"\n\
         [linear]\nteams = [\"ENG\"]\nprojects = [\"Other\"]\n",
    )
    .unwrap();

    fixture.run_now("build").await.unwrap();
    let (run, report) = ended(&fixture).await;

    assert_eq!(run.outcome, RunOutcome::Succeeded, "{:?}", run.reason);
    let made = report.started[0].workspace;
    let head = git(&folder(&fixture, made), &["rev-parse", "HEAD"]);
    assert_eq!(head, merged);
    let workspace = {
        let records = fixture.shared.state.records();
        records.workspaces[&made].workspace.clone()
    };
    assert_eq!(workspace.base.expect("a Base branch").as_str(), "main");
    assert!(
        matches!(&workspace.source, Source::Issue { url, .. } if url == "https://github.com/o/r/issues/1"),
        "{:?}",
        workspace.source
    );
}
