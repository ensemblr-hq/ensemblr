//! The setup script's fingerprint, through `opened` as the first detail
//! subscriber would call it: in-crate, since subscriptions are the
//! server's (phase plan §6.1 #9).

use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use ensemblr_core::events::{NamedBy, WORKSPACE, WorkspaceEvent};
use ensemblr_core::{
    BoardColumn, BranchName, NameState, Ownership, ProjectId, Source, WorkspaceId, WorkspaceName,
};
use ensemblr_event::Subject;
use ensemblr_protocol::{NewWorkspace, Notice, Request, Response, SetupState, SourceRequest};

use crate::config::Config;
use crate::control::ops::workspace::tests::fixture::config;
use crate::shared::Shared;
use crate::store::{WorkspacePlace, put_workspace_place};
use crate::{ops, spawn};

/// Runs `script` in `dir` the way the daemon runs a script, with the
/// test's git variables: no user or system config, none of Ensemblr's
/// variables (ADR 0106).
async fn shell(config: &Config, dir: &Path, script: &str) {
    let status = spawn::script(config, script)
        .current_dir(dir)
        .envs(config.git_env.iter().map(|(name, value)| (name, value)))
        .status()
        .await
        .unwrap();
    assert!(status.success(), "{script} failed");
}

/// The settings file whose setup script runs `setup` after logging a line
/// to `log`.
fn settings(log: &Path, setup: &str) -> String {
    format!(
        "[git]\nbranch_prefix = \"t/\"\n\n[scripts]\nsetup = \"echo ran >> '{}'; {setup}\"\n",
        log.display()
    )
}

/// Commits what is in `root` as a new repository, opens a daemon under `top`
/// with the test's config and adds the repository as a Project.
///
/// Returns the daemon and the Project's id.
async fn open_project(top: &Path, root: &Path) -> (Arc<Shared>, ProjectId) {
    open_with(config(top), root).await
}

/// [`open_project`] with the daemon's `config`.
async fn open_with(config: Config, root: &Path) -> (Arc<Shared>, ProjectId) {
    shell(
        &config,
        root,
        "git init --quiet --initial-branch main && git add . && git commit --quiet --message first",
    )
    .await;
    let shared = Shared::open(config).unwrap();
    let added = ops::handle(
        &shared,
        Request::AddProject {
            path: root.to_owned(),
        },
    )
    .await;
    let Ok(Response::Project { project }) = added else {
        panic!("no Project: {added:?}");
    };
    (shared, project.id)
}

/// Waits, at most 10 seconds, for `workspace`'s setup to finish, and says
/// how.
async fn finished(shared: &Shared, workspace: WorkspaceId) -> SetupState {
    let deadline = Instant::now() + Duration::from_secs(10);
    while shared.state.setups().contains_key(&workspace) && Instant::now() < deadline {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    shared.state.records().workspaces[&workspace].setup
}

fn runs(log: &Path) -> usize {
    fs::read_to_string(log).map_or(0, |log| log.lines().count())
}

/// Opens `workspace` as its first detail subscriber does, and waits.
async fn open(shared: &Arc<Shared>, workspace: WorkspaceId) -> SetupState {
    super::opened(shared, workspace);
    finished(shared, workspace).await
}

/// Edits the worktree's settings and reads them again, as the watcher's
/// batch would.
fn edit(shared: &Shared, workspace: WorkspaceId, worktree: &Path, log: &Path, setup: &str) {
    fs::write(
        worktree.join(".ensemblr/settings.toml"),
        settings(log, setup),
    )
    .unwrap();
    super::reread_settings(shared, workspace);
}

#[tokio::test]
async fn setup_runs_again_only_when_its_command_or_a_lockfile_changed() {
    let temp = tempfile::tempdir().unwrap();
    let top = temp.path();
    let (root, log) = (top.join("repo"), top.join("setup.log"));
    fs::create_dir_all(root.join(".ensemblr")).unwrap();
    fs::write(root.join(".ensemblr/settings.toml"), settings(&log, "true")).unwrap();
    fs::write(root.join("Cargo.lock"), "# one\n").unwrap();
    let (shared, project) = open_project(top, &root).await;
    let created = ops::handle(
        &shared,
        Request::CreateWorkspace(NewWorkspace {
            id: None,
            project,
            source: SourceRequest::DefaultBranch,
            base: None,
            name: None,
            prompt: None,
        }),
    )
    .await;
    let Ok(Response::Workspace { summary, .. }) = created else {
        panic!("{created:?}");
    };
    let workspace = summary.id;
    let worktree: PathBuf = shared.state.records().workspaces[&workspace]
        .place
        .path
        .clone();
    assert_eq!(finished(&shared, workspace).await, SetupState::Succeeded);
    shared.close();
    drop(shared);

    let shared = Shared::open(config(top)).unwrap();
    assert_eq!(open(&shared, workspace).await, SetupState::Skipped);
    assert_eq!(runs(&log), 1);
    fs::write(worktree.join("Cargo.lock"), "# two\n").unwrap();
    assert_eq!(open(&shared, workspace).await, SetupState::Succeeded);
    assert_eq!(runs(&log), 2);
    edit(&shared, workspace, &worktree, &log, "true; true");
    assert_eq!(open(&shared, workspace).await, SetupState::Succeeded);
    assert_eq!(runs(&log), 3);
    edit(&shared, workspace, &worktree, &log, "exit 1");
    assert_eq!(
        open(&shared, workspace).await,
        SetupState::Failed { status: Some(1) }
    );
    assert_eq!(
        open(&shared, workspace).await,
        SetupState::Failed { status: Some(1) }
    );
    assert_eq!(runs(&log), 5);
    edit(&shared, workspace, &worktree, &log, "true");
    assert_eq!(open(&shared, workspace).await, SetupState::Succeeded);
    assert_eq!(open(&shared, workspace).await, SetupState::Skipped);
    assert_eq!(runs(&log), 6);

    ops::handle(&shared, Request::ArchiveWorkspace { workspace })
        .await
        .unwrap();
    ops::handle(&shared, Request::RestoreWorkspace { workspace })
        .await
        .unwrap();

    assert_eq!(finished(&shared, workspace).await, SetupState::Succeeded);
    assert_eq!(runs(&log), 7);
    shared.close();
}

#[tokio::test]
async fn a_new_workspace_takes_the_id_the_client_picked_once() {
    let temp = tempfile::tempdir().unwrap();
    let top = temp.path();
    let root = top.join("repo");
    fs::create_dir_all(&root).unwrap();
    fs::write(root.join("README.md"), "# repo\n").unwrap();
    let (shared, project) = open_project(top, &root).await;
    let picked = WorkspaceId::from_uuid(uuid::Uuid::now_v7());
    let create = || {
        Request::CreateWorkspace(NewWorkspace {
            id: Some(picked),
            project,
            source: SourceRequest::DefaultBranch,
            base: None,
            name: None,
            prompt: None,
        })
    };
    let created = ops::handle(&shared, create()).await;
    let Ok(Response::Workspace { summary, .. }) = created else {
        panic!("{created:?}");
    };
    assert_eq!(summary.id, picked);
    let again = ops::handle(&shared, create()).await;
    assert!(
        matches!(&again, Err(ensemblr_protocol::Failure::InvalidRequest { field }) if field == "id"),
        "{again:?}"
    );
    shared.close();
}

/// Asks to delete `fixture`'s Workspace as untouched and checks the daemon
/// refuses because it was touched.
async fn assert_refused_as_touched(
    fixture: &crate::control::ops::workspace::tests::fixture::Fixture,
) {
    let refused = ops::answer(
        &fixture.shared,
        Request::DeleteUntouchedWorkspace {
            workspace: fixture.workspace,
        },
    )
    .await;
    assert_eq!(
        refused,
        Err(ensemblr_protocol::Failure::WorkspaceTouched {
            workspace: fixture.workspace
        })
    );
}

#[tokio::test]
async fn a_name_that_git_refuses_still_leaves_a_published_workspace() {
    let temp = tempfile::tempdir().unwrap();
    let top = temp.path();
    let root = top.join("repo");
    fs::create_dir_all(&root).unwrap();
    fs::write(root.join("README.md"), "# repo\n").unwrap();
    let git = top.join("git");
    fs::write(
        &git,
        "#!/bin/sh\ncase \" $* \" in *\" branch -m \"*) exit 1 ;; esac\nexec git \"$@\"\n",
    )
    .unwrap();
    fs::set_permissions(&git, fs::Permissions::from_mode(0o755)).unwrap();
    let (shared, project) = open_with(Config { git, ..config(top) }, &root).await;

    let created = ops::handle(
        &shared,
        Request::CreateWorkspace(NewWorkspace {
            id: None,
            project,
            source: SourceRequest::DefaultBranch,
            base: None,
            name: None,
            prompt: Some("Fix the login redirect".to_owned()),
        }),
    )
    .await;

    let Ok(Response::Workspace { notices, .. }) = created else {
        panic!("{created:?}");
    };
    assert!(notices.contains(&Notice::NameKept), "{notices:?}");
    shared.close();
}

#[tokio::test]
async fn a_name_that_cannot_be_recorded_leaves_the_branch_as_it_was() {
    let temp = tempfile::tempdir().unwrap();
    let top = temp.path();
    let root = top.join("repo");
    fs::create_dir_all(&root).unwrap();
    fs::write(root.join("README.md"), "# repo\n").unwrap();
    let (shared, project) = open_project(top, &root).await;
    shared
        .state
        .store()
        .local(|sql| {
            sql.execute_batch(
                "CREATE TRIGGER refuse_name BEFORE INSERT ON events \
                 WHEN EXISTS (SELECT 1 FROM events WHERE subject = NEW.subject) \
                 BEGIN SELECT RAISE(ABORT, 'test write failure'); END;",
            )?;
            Ok(())
        })
        .unwrap();

    let created = ops::handle(
        &shared,
        Request::CreateWorkspace(NewWorkspace {
            id: None,
            project,
            source: SourceRequest::DefaultBranch,
            base: None,
            name: None,
            prompt: Some("Fix the login redirect".to_owned()),
        }),
    )
    .await;

    let Ok(Response::Workspace {
        summary, notices, ..
    }) = created
    else {
        panic!("{created:?}");
    };
    assert!(notices.contains(&Notice::NameKept), "{notices:?}");
    let entry = shared.state.records().workspaces[&summary.id].clone();
    let head = std::process::Command::new("git")
        .arg("-C")
        .arg(&entry.place.path)
        .args(["symbolic-ref", "--short", "HEAD"])
        .output()
        .unwrap();
    assert_eq!(
        String::from_utf8_lossy(&head.stdout).trim(),
        entry.workspace.branch.as_str()
    );
    shared.close();
}

#[tokio::test]
async fn a_restore_that_cannot_be_recorded_stops_showing_as_restoring() {
    let fixture = crate::control::ops::workspace::tests::fixture::Fixture::new().await;
    let (shared, workspace) = (&fixture.shared, fixture.workspace);
    ops::handle(shared, Request::ArchiveWorkspace { workspace })
        .await
        .unwrap();
    let before = shared.state.records().workspaces[&workspace].work;
    shared
        .state
        .store()
        .local(|sql| {
            sql.execute_batch(
                "CREATE TRIGGER refuse_restore BEFORE INSERT ON events \
                 BEGIN SELECT RAISE(ABORT, 'test write failure'); END;",
            )?;
            Ok(())
        })
        .unwrap();

    let refused = ops::handle(shared, Request::RestoreWorkspace { workspace }).await;

    assert!(refused.is_err(), "{refused:?}");
    assert_eq!(shared.state.records().workspaces[&workspace].work, before);
    shared.close();
}

#[tokio::test]
async fn untouched_deletion_reads_git_even_when_the_watcher_still_says_clean() {
    use ensemblr_protocol::ChangeTotals;
    let fixture = crate::control::ops::workspace::tests::fixture::Fixture::new().await;
    fixture.shared.live.hub.put_changes(
        fixture.workspace,
        ChangeTotals {
            files: 0,
            added: 0,
            removed: 0,
            ahead: 0,
            behind: 0,
        },
        Vec::new(),
    );
    let file = fixture.worktree.join("new-work.txt");
    fs::write(&file, "keep this work").unwrap();
    assert_eq!(
        fixture
            .shared
            .live
            .hub
            .changes(fixture.workspace)
            .unwrap()
            .files,
        0
    );
    assert_refused_as_touched(&fixture).await;
    assert_eq!(fs::read_to_string(file).unwrap(), "keep this work");
}

/// The staged file is gone from the working copy, so HEAD against the
/// worktree shows nothing.
#[tokio::test]
async fn untouched_deletion_refuses_a_workspace_holding_only_a_staged_change() {
    let fixture = crate::control::ops::workspace::tests::fixture::Fixture::new().await;
    let file = fixture.worktree.join("staged.txt");
    fs::write(&file, "staged work").unwrap();
    let added = std::process::Command::new("git")
        .arg("-C")
        .arg(&fixture.worktree)
        .args(["add", "staged.txt"])
        .status()
        .unwrap();
    assert!(added.success());
    fs::remove_file(&file).unwrap();

    assert_refused_as_touched(&fixture).await;
    assert!(fixture.worktree.exists());
}

#[tokio::test]
async fn untouched_deletion_refuses_an_unresolved_base() {
    let fixture = crate::control::ops::workspace::tests::fixture::Fixture::new().await;
    fixture
        .shared
        .state
        .records_mut()
        .workspaces
        .get_mut(&fixture.workspace)
        .unwrap()
        .workspace
        .base = Some(ensemblr_core::BaseBranch::new("missing-base").unwrap());
    assert_refused_as_touched(&fixture).await;
    assert!(fixture.worktree.exists());
}

#[test]
fn keeping_context_out_of_git_never_writes_through_a_link_the_branch_committed() {
    let temp = tempfile::tempdir().unwrap();
    let (worktree, outside) = (temp.path().join("worktree"), temp.path().join("home"));
    fs::create_dir_all(worktree.join("linked/.context")).unwrap();
    fs::create_dir_all(&outside).unwrap();
    fs::write(outside.join(".zshrc"), "precious").unwrap();
    // `.context` itself a link, and a real `.context` whose `.gitignore` is one.
    std::os::unix::fs::symlink(&outside, worktree.join(".context")).unwrap();
    std::os::unix::fs::symlink(
        outside.join(".zshrc"),
        worktree.join("linked/.context/.gitignore"),
    )
    .unwrap();

    assert!(super::create::write_context_ignore(&worktree).is_err());
    assert!(super::create::write_context_ignore(&worktree.join("linked")).is_err());

    assert_eq!(
        fs::read_to_string(outside.join(".zshrc")).unwrap(),
        "precious"
    );
    assert!(!outside.join(".gitignore").exists());
}

#[tokio::test]
async fn an_archive_script_past_its_patience_is_stopped_with_what_it_started() {
    let temp = tempfile::tempdir().unwrap();
    let config = config(temp.path());
    let marker = temp.path().join("still-running");
    // The child of the script outlives a kill of the shell alone, and both
    // ignore `SIGTERM`.
    let script = format!(
        "trap '' TERM; (sleep 2; touch '{}') & wait",
        marker.display()
    );
    let child = spawn::script(&config, &script).spawn().unwrap();

    let started = Instant::now();
    let status = super::archive::wait_or_stop(child, Duration::from_millis(200)).await;

    assert_eq!(status, None);
    assert!(started.elapsed() < Duration::from_secs(2));
    tokio::time::sleep(Duration::from_millis(2500)).await;
    assert!(!marker.exists(), "the script's group kept running");
}

#[tokio::test]
async fn an_archive_script_that_exits_takes_what_it_left_running_with_it() {
    let temp = tempfile::tempdir().unwrap();
    let config = config(temp.path());
    let marker = temp.path().join("still-running");
    let script = format!("(sleep 1; touch '{}') & exit 0", marker.display());
    let child = spawn::script(&config, &script).spawn().unwrap();

    let status = super::archive::wait_or_stop(child, Duration::from_secs(10)).await;

    assert_eq!(status, Some(0));
    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert!(!marker.exists(), "a worker the script left kept running");
}

/// The original source of a Workspace in the repair fixture.
#[derive(Clone, Copy)]
enum LegacySource {
    Cut,
    Branch(&'static str),
    PullRequest,
}

impl LegacySource {
    /// Returns ownership and source for the fixture's `label` and current `branch`.
    fn resolve(self, label: &str, branch: &BranchName) -> (Ownership, Source) {
        match self {
            Self::Cut => (Ownership::Cut, Source::DefaultBranch),
            Self::Branch(original) => (
                Ownership::Adopted,
                Source::Branch {
                    name: BranchName::new(original).unwrap(),
                    duplicate: false,
                },
            ),
            Self::PullRequest => (
                Ownership::Adopted,
                Source::PullRequest {
                    number: 1,
                    url: "https://github.com/octocat/demo/pull/1".to_owned(),
                    title: label.to_owned(),
                    head: branch.clone(),
                    from: None,
                },
            ),
        }
    }
}

/// Stored name, current branch, source, prior naming event, and expected name.
const LEGACY_NAME_CASES: &[(&str, &str, LegacySource, Option<NamedBy>, &str)] = &[
    (
        "aa-290-form",
        "octocat/aa-290-form",
        LegacySource::Cut,
        None,
        "AA-290 Form",
    ),
    (
        "legacy-agent",
        "octocat/legacy-agent",
        LegacySource::Cut,
        Some(NamedBy::Agent),
        "Legacy agent",
    ),
    (
        "old-draft",
        "octocat/old-draft",
        LegacySource::Cut,
        Some(NamedBy::Provisional),
        "Old draft",
    ),
    (
        "fix-login",
        "octocat/fix-login-2",
        LegacySource::Cut,
        None,
        "Fix login",
    ),
    (
        "fix-login",
        "octocat/fix-login-v1",
        LegacySource::Cut,
        None,
        "Fix login",
    ),
    (
        "octocat fix-login",
        "octocat/fix-login",
        LegacySource::Branch("octocat/fix-login"),
        None,
        "Fix login",
    ),
    (
        "my-name",
        "octocat/another-branch",
        LegacySource::Branch("octocat/another-branch"),
        None,
        "my-name",
    ),
    (
        "my-name",
        "octocat/my-name",
        LegacySource::Cut,
        Some(NamedBy::User),
        "my-name",
    ),
    (
        "saint-saens",
        "octocat/saint-saens",
        LegacySource::Cut,
        None,
        "saint-saens",
    ),
    (
        "Gregson-Williams",
        "octocat/gregson-williams-v1",
        LegacySource::Cut,
        Some(NamedBy::Provisional),
        "Gregson-Williams",
    ),
    (
        "fix-login",
        "octocat/fix-login-v1",
        LegacySource::Branch("octocat/fix-login"),
        None,
        "Fix login",
    ),
    (
        "octocat fix-login",
        "octocat/fix-login-v1",
        LegacySource::Branch("octocat/fix-login"),
        None,
        "Fix login",
    ),
    (
        "fix login",
        "fix/login",
        LegacySource::Branch("fix/login"),
        None,
        "fix login",
    ),
    (
        "release 1.2.3",
        "release/1.2.3",
        LegacySource::PullRequest,
        None,
        "release 1.2.3",
    ),
    (
        "release candidate-1",
        "release/candidate-1",
        LegacySource::PullRequest,
        None,
        "release candidate-1",
    ),
];

/// Checks startup repair of legacy creation and naming events and its idempotence.
#[tokio::test]
async fn startup_repairs_only_names_the_user_never_set() {
    let temp = tempfile::tempdir().unwrap();
    let top = temp.path();
    let shared = Shared::open(config(top)).unwrap();
    let repo = top.join("repo");
    fs::create_dir(&repo).unwrap();
    shell(&config(top), &repo, "git init --quiet").await;
    let Response::Project { project } = ops::handle(&shared, Request::AddProject { path: repo })
        .await
        .unwrap()
    else {
        panic!("no Project");
    };
    let mut fixtures = Vec::new();
    for (port, &(label, branch, source, by, expected)) in (9000..).zip(LEGACY_NAME_CASES) {
        let placeholder = label == "saint-saens";
        let id = WorkspaceId::from_uuid(uuid::Uuid::now_v7());
        let subject = Subject {
            kind: WORKSPACE,
            id: id.uuid(),
        };
        let place = WorkspacePlace {
            path: top.join(port.to_string()),
            slug: label.to_owned(),
            port,
        };
        let branch = BranchName::new(branch).unwrap();
        let name = WorkspaceName::new(label).unwrap();
        let (ownership, source) = source.resolve(label, &branch);
        let event = WorkspaceEvent::Created {
            project: project.id,
            name: name.clone(),
            naming: NameState {
                placeholder,
                ..NameState::default()
            },
            branch: branch.clone(),
            ownership,
            base: None,
            source,
            column: BoardColumn::InProgress,
            issues: Vec::new(),
        };
        let mut events = vec![event];
        if let Some(by) = by {
            events.push(WorkspaceEvent::Named {
                name: Some(name),
                branch: None,
                by,
            });
        }
        let count = events.len() + usize::from(label != expected);
        shared
            .state
            .store()
            .record_events(WORKSPACE, id.uuid(), &events, |sql| {
                put_workspace_place(sql, id, &place)
            })
            .unwrap();
        let naming = NameState {
            placeholder,
            named: by == Some(NamedBy::Agent),
            provisional: by == Some(NamedBy::Provisional),
        };
        fixtures.push((subject, id, expected, naming, place, branch, count));
    }
    shared.close();
    drop(shared);

    for _ in 0..2 {
        let shared = Shared::open(config(top)).unwrap();
        for (subject, id, expected, naming, place, branch, count) in &fixtures {
            let records = shared.state.records();
            let entry = &records.workspaces[id];
            assert_eq!(entry.workspace.name.as_str(), *expected);
            assert_eq!(&entry.workspace.branch, branch);
            assert_eq!(entry.workspace.naming, *naming);
            assert_eq!(&entry.place, place);
            drop(records);
            assert_eq!(
                shared.state.store().subject_events(*subject).unwrap().len(),
                *count
            );
        }
        shared.close();
    }
}
