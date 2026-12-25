#![expect(
    clippy::unwrap_used,
    reason = "a broken synthetic cutover fixture should fail at the exact assertion"
)]

use crate::support::PATIENCE;
use std::collections::BTreeSet;
use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::support::cutover::legacy_root::{ConfigCase, LegacyRoot, git_text};
use crate::support::cutover::manifest::Manifest;
use ensemblr_client::settings::Followed;
use ensemblr_client::{Client, connect_or_start_for_desktop};
use ensemblr_core::config::patch::ConfigChange;
use ensemblr_core::config::spec::SettingId;
use ensemblr_core::cutover::{CutoverPathProblem, CutoverSkipReason, CutoverVerdict};
use ensemblr_core::paths::Places;
use ensemblr_core::product::{Channel, Product, UpdatePolicy};
use ensemblr_core::root::{RootProblem, RootVerdict};
use ensemblr_core::setup::{CheckId, CheckState};
use ensemblr_core::{HarnessId, ProjectId};
use ensemblr_daemon::{Config, Daemon, testing::InProcess};
use ensemblr_protocol::{
    CutoverApplyProblem, CutoverFailure, CutoverRequest, CutoverResource, CutoverResponse,
    CutoverScanProblem, Failure, Request, Response,
};
use tokio::time::{sleep, timeout};

/// The scan's git limit where a test hangs a `git` command and waits for it to
/// be given up on: long enough that the commands around it, on a busy machine,
/// don't run into it too.
const HUNG_GIT_LIMIT: Duration = Duration::from_secs(20);

/// A release fixture with a temporary HOME and no real Harnesses.
fn config(fixture: &LegacyRoot, update_policy: UpdatePolicy) -> Config {
    let places = Places {
        root: fixture.places.root.clone(),
        config_dir: if cfg!(target_os = "macos") {
            fixture
                .places
                .home
                .join("Library/Application Support/Ensemblr")
        } else {
            fixture.places.config_dir.clone()
        },
        data_dir: fixture.places.data_dir.clone(),
        socket: fixture.places.runtime_dir.join("daemon.sock"),
    };
    let mut config = Config::new(places).without_file_watching();
    config.checkpoint_limit = PATIENCE;
    config.cutover_git_limit = PATIENCE;
    config.product = Product {
        channel: Channel::Release,
        update_policy,
    };
    config.harnesses = false;
    config.harness_homes.home.clone_from(&fixture.places.home);
    config.harness_homes.codex = fixture.places.home.join(".codex");
    config.harness_homes.pi = fixture.places.home.join(".pi/agent");
    config.path = fixture
        .command_environment()
        .get(&OsString::from("PATH"))
        .cloned()
        .unwrap_or_default();
    config.git_env = fixture
        .command_environment()
        .iter()
        .map(|(name, value)| (name.clone(), value.clone()))
        .collect();
    config
}

/// Reviews the fixture daemon's default root without changing it.
async fn review_selected(daemon: &InProcess) -> Result<Response, Failure> {
    let request = |confirmed_root| Request::Cutover(CutoverRequest::Review { confirmed_root });
    let Response::Cutover(CutoverResponse::ChooseRoot { suggested_root }) =
        daemon.request(request(None)).await?
    else {
        panic!("expected a root choice");
    };
    daemon.request(request(Some(suggested_root))).await
}

/// Extracts the plan for the fixture daemon's confirmed default root.
async fn dry_run(daemon: &InProcess) -> ensemblr_core::cutover::CutoverPlan {
    match review_selected(daemon).await.unwrap() {
        Response::Cutover(CutoverResponse::Plan { plan }) => plan,
        answer => panic!("cutover review answered {answer:?}"),
    }
}

/// The native paths discover the same legacy Git and Session facts on both systems.
#[tokio::test]
async fn dry_run_is_pure_deterministic_and_explicit() {
    let fixture = LegacyRoot::build(ConfigCase::Valid).unwrap();
    let _shared_fixture_parts = (
        &fixture.malformed_config,
        &fixture.singleton_lock,
        &fixture.electron_dir,
        &fixture.fake_proc,
        &fixture.workspaces,
        &fixture.harness,
    );
    let daemon = InProcess::open(config(&fixture, UpdatePolicy::SelfUpdating)).unwrap();
    let before = fixture.manifest().unwrap();
    let outside_before = fixture.outside_manifest().unwrap();

    let first = dry_run(&daemon).await;
    assert_eq!(
        PathBuf::from(first.facts.places.source_config.as_str()),
        fixture.places.config_dir.canonicalize().unwrap()
    );
    assert_eq!(
        PathBuf::from(first.facts.places.destination_config.as_str()),
        config(&fixture, UpdatePolicy::SelfUpdating)
            .places
            .config_dir
            .canonicalize()
            .unwrap()
    );
    let second = dry_run(&daemon).await;

    assert_eq!(first, second);
    assert_eq!(first.facts.projects.len(), 3);
    assert_eq!(
        first
            .facts
            .projects
            .iter()
            .filter(|project| project.verdict == CutoverVerdict::Adopt)
            .count(),
        3
    );
    assert_eq!(
        first
            .facts
            .workspaces
            .iter()
            .filter(|workspace| workspace.verdict == CutoverVerdict::Adopt)
            .count(),
        5
    );
    assert_eq!(first.facts.sessions.len(), 3);
    assert!(first.facts.skips.iter().any(|skip| {
        skip.reason == CutoverSkipReason::NotRepository
            && skip.item.as_deref() == Some("repos/notes")
    }));
    #[cfg(target_os = "linux")]
    assert!(first.facts.skips.iter().any(|skip| {
        matches!(
            skip.reason,
            CutoverSkipReason::UnsafePath {
                problem: CutoverPathProblem::NonUtf8
            }
        ) && skip.item.is_none()
    }));
    assert_eq!(first.facts.not_migrated.len(), 4);

    let after = fixture.manifest().unwrap();
    let outside_after = fixture.outside_manifest().unwrap();
    assert_eq!(before.changes_outside(&after, &[]), Vec::<PathBuf>::new());
    assert_eq!(
        outside_before.changes_outside(&outside_after, &[]),
        Vec::<PathBuf>::new()
    );
    daemon.close();
}

/// A developer daemon refuses a legacy cutover review.
#[tokio::test]
async fn cutover_is_for_release_builds_only() {
    let fixture = LegacyRoot::build(ConfigCase::Valid).unwrap();
    let developer = InProcess::open(config(&fixture, UpdatePolicy::Developer)).unwrap();
    assert_eq!(
        review_selected(&developer).await,
        Err(Failure::Cutover(CutoverFailure::WrongChannel {
            channel: Channel::Release,
        }))
    );
    developer.close();
}

/// A malformed legacy config returns the typed parse failure.
#[tokio::test]
async fn cutover_refuses_malformed_config() {
    let malformed_fixture = LegacyRoot::build(ConfigCase::Malformed).unwrap();
    let malformed =
        InProcess::open(config(&malformed_fixture, UpdatePolicy::SelfUpdating)).unwrap();
    assert_eq!(
        review_selected(&malformed).await,
        Err(Failure::Cutover(CutoverFailure::Scan {
            detail: CutoverScanProblem::ConfigParse,
        }))
    );
    malformed.close();
}

/// Linux inspects live command lines and does not trust a stale singleton lock.
#[cfg(target_os = "linux")]
#[tokio::test]
async fn cutover_refuses_running_legacy() {
    let running_fixture = LegacyRoot::build(ConfigCase::Valid).unwrap();
    let legacy = running_fixture.spawn_legacy_process().unwrap();
    assert_ne!(legacy.id(), 0);
    let running = InProcess::open(config(&running_fixture, UpdatePolicy::SelfUpdating)).unwrap();
    assert_eq!(
        review_selected(&running).await,
        Err(Failure::Cutover(CutoverFailure::LegacyRunning))
    );
    running.close();

    let unrelated_fixture = LegacyRoot::build(ConfigCase::Valid).unwrap();
    fs::remove_file(&unrelated_fixture.singleton_lock).unwrap();
    symlink(
        format!("hostile-lock-{}", std::process::id()),
        &unrelated_fixture.singleton_lock,
    )
    .unwrap();
    let unrelated =
        InProcess::open(config(&unrelated_fixture, UpdatePolicy::SelfUpdating)).unwrap();
    let _ = dry_run(&unrelated).await;
    unrelated.close();
}

/// Refuses a symlinked workspace container or an oversized legacy config.
#[tokio::test]
async fn scanner_rejects_symlinked_containers_and_bounded_config() {
    let symlinked_fixture = LegacyRoot::build(ConfigCase::Valid).unwrap();
    let repos = symlinked_fixture.places.root.join("repos");
    let moved = symlinked_fixture.top().join("moved-repos");
    fs::rename(&repos, &moved).unwrap();
    symlink(&moved, &repos).unwrap();
    let symlinked =
        InProcess::open(config(&symlinked_fixture, UpdatePolicy::SelfUpdating)).unwrap();
    assert_eq!(
        review_selected(&symlinked).await,
        Err(Failure::Cutover(CutoverFailure::UnsafeSource {
            path_problem: CutoverPathProblem::Symlink,
        }))
    );
    symlinked.close();

    let oversized_fixture = LegacyRoot::build(ConfigCase::Valid).unwrap();
    fs::write(&oversized_fixture.config, vec![b' '; 1024 * 1024 + 1]).unwrap();
    let oversized =
        InProcess::open(config(&oversized_fixture, UpdatePolicy::SelfUpdating)).unwrap();
    assert_eq!(
        review_selected(&oversized).await,
        Err(Failure::Cutover(CutoverFailure::Scan {
            detail: CutoverScanProblem::ResourceLimit {
                resource: CutoverResource::ConfigBytes,
            },
        }))
    );
    oversized.close();
}

/// Bounds cutover Git commands by execution time and output size.
#[tokio::test]
async fn scanner_bounds_hostile_git_deadlines_and_output() {
    let hanging_fixture = LegacyRoot::build(ConfigCase::Valid).unwrap();
    let hanging_command = hanging_fixture.top().join("hostile-git-hang");
    let hanging_pid = hanging_fixture.top().join("hostile-git.pid");
    write_executable(
        &hanging_command,
        "#!/bin/sh\nprintf '%s\\n' \"$$\" > \"$HOSTILE_GIT_PID\"\nexec sleep 300\n",
    );
    let mut hanging_config = config(&hanging_fixture, UpdatePolicy::SelfUpdating);
    hanging_config.git = hanging_command;
    hanging_config.cutover_git_limit = HUNG_GIT_LIMIT;
    hanging_config
        .git_env
        .push(("HOSTILE_GIT_PID".into(), hanging_pid.as_os_str().to_owned()));
    let hanging = InProcess::open(hanging_config).unwrap();
    let started = Instant::now();
    assert_eq!(
        review_selected(&hanging).await,
        Err(Failure::Cutover(CutoverFailure::Scan {
            detail: CutoverScanProblem::GitTimeout,
        }))
    );
    assert!(started.elapsed() < PATIENCE);
    let pid = fs::read_to_string(&hanging_pid).unwrap();
    let pid = rustix::process::Pid::from_raw(pid.trim().parse().unwrap()).unwrap();
    assert_eq!(
        rustix::process::test_kill_process(pid),
        Err(rustix::io::Errno::SRCH)
    );
    hanging.close();

    let oversized_fixture = LegacyRoot::build(ConfigCase::Valid).unwrap();
    let oversized_command = oversized_fixture.top().join("hostile-git-output");
    write_executable(&oversized_command, "#!/bin/sh\nhead -c 131072 /dev/zero\n");
    let mut oversized_config = config(&oversized_fixture, UpdatePolicy::SelfUpdating);
    oversized_config.git = oversized_command;
    let oversized = InProcess::open(oversized_config).unwrap();
    assert_eq!(
        review_selected(&oversized).await,
        Err(Failure::Cutover(CutoverFailure::Scan {
            detail: CutoverScanProblem::ResourceLimit {
                resource: CutoverResource::GitOutputBytes,
            },
        }))
    );
    oversized.close();
}

/// Runs Git in a fixture checkout and fails the test if it exits unsuccessfully.
fn fixture_git(fixture: &LegacyRoot, cwd: &Path, args: &[&str]) {
    git_text(cwd, args, fixture.command_environment()).unwrap();
}

/// Only the primary checkout is eligible, regardless of the names under `repos/`.
#[tokio::test]
async fn linked_checkouts_under_repos_cannot_become_projects() {
    for main_name in ["a-main", "z-main", "external-main"] {
        let fixture = LegacyRoot::build(ConfigCase::Valid).unwrap();
        let root = fixture.top().join("confirmed");
        let repos = root.join("repos");
        fs::create_dir_all(&repos).unwrap();
        let main = if main_name == "external-main" {
            fixture.top().join(main_name)
        } else {
            repos.join(main_name)
        };
        let linked = repos.join("linked");
        fixture_git(
            &fixture,
            &root,
            &[
                "clone",
                "--quiet",
                fixture.repositories[0].to_str().unwrap(),
                main.to_str().unwrap(),
            ],
        );
        fixture_git(
            &fixture,
            &main,
            &[
                "worktree",
                "add",
                "--quiet",
                "-b",
                "linked",
                linked.to_str().unwrap(),
            ],
        );

        let mut config = config(&fixture, UpdatePolicy::SelfUpdating);
        config.places.root = root.clone();
        let daemon = InProcess::open(config).unwrap();
        let plan = dry_run(&daemon).await;
        assert!(plan.facts.skips.iter().any(|skip| {
            skip.item.as_deref() == Some("repos/linked")
                && skip.reason == CutoverSkipReason::NotRepository
        }));
        let names = plan
            .facts
            .projects
            .iter()
            .map(|project| project.name.as_str())
            .collect::<Vec<_>>();
        if main_name == "external-main" {
            assert_eq!(names.as_slice(), &[] as &[&str]);
        } else {
            assert_eq!(names, [main_name]);
        }
        daemon
            .request(Request::Cutover(CutoverRequest::ApplyReview {
                confirmed_root: root,
                fingerprint: plan.fingerprint,
            }))
            .await
            .unwrap();
        daemon.close();
    }
}

/// An exact branch name survives a tag collision, while detached checkouts retain their verdicts.
#[tokio::test]
async fn scan_reads_branch_names_from_full_refs() {
    let fixture = LegacyRoot::build(ConfigCase::Valid).unwrap();
    let alpha = fixture.places.root.join("repos/alpha");
    let beta = fixture.places.root.join("repos/beta");
    let detached = fixture
        .workspaces
        .iter()
        .find(|workspace| workspace.label == "chopin")
        .unwrap();
    fixture_git(&fixture, &alpha, &["tag", "main"]);
    fixture_git(&fixture, &alpha, &["tag", "psoldunov/the-new-thing"]);
    fixture_git(
        &fixture,
        &beta,
        &["checkout", "--quiet", "--detach", "HEAD"],
    );
    fixture_git(
        &fixture,
        &detached.path,
        &["checkout", "--quiet", "--detach", "HEAD"],
    );

    let daemon = InProcess::open(config(&fixture, UpdatePolicy::SelfUpdating)).unwrap();
    let plan = dry_run(&daemon).await;
    let branch = |name| {
        plan.facts
            .projects
            .iter()
            .find(|project| project.name == name)
            .unwrap()
            .branch
            .as_deref()
    };
    assert_eq!(branch("alpha"), Some("main"));
    assert_eq!(branch("beta"), None);
    assert!(
        plan.facts
            .workspaces
            .iter()
            .any(|workspace| workspace.branch == "psoldunov/the-new-thing")
    );
    assert!(plan.facts.skips.iter().any(|skip| {
        skip.item
            .as_deref()
            .is_some_and(|item| item.ends_with("/chopin"))
            && skip.reason == CutoverSkipReason::BrokenWorktree
    }));
    daemon.close();
}

/// The default fixture homes and the resolved Codex and Pi overrides find the same Sessions.
#[tokio::test]
async fn scan_uses_the_daemons_resolved_harness_homes() {
    let fixture = LegacyRoot::build(ConfigCase::Valid).unwrap();
    let mut config = config(&fixture, UpdatePolicy::SelfUpdating);
    let defaults = InProcess::open(config.clone()).unwrap();
    let sessions = dry_run(&defaults).await.facts.sessions;
    assert_eq!(sessions.len(), 3);
    defaults.close();

    config.harness_homes.codex = fixture.top().join("codex-override");
    config.harness_homes.pi = fixture.top().join("pi-override");
    fs::rename(&fixture.harness.codex_home, &config.harness_homes.codex).unwrap();
    fs::rename(&fixture.harness.pi_home, &config.harness_homes.pi).unwrap();
    let overridden = InProcess::open(config).unwrap();
    assert_eq!(dry_run(&overridden).await.facts.sessions, sessions);
    overridden.close();
}

#[tokio::test]
async fn duplicate_harness_ids_are_deduplicated_or_reported_as_collisions() {
    let same_fixture = LegacyRoot::build(ConfigCase::Valid).unwrap();
    same_fixture.duplicate_claude_session("schubert").unwrap();
    let same = InProcess::open(config(&same_fixture, UpdatePolicy::SelfUpdating)).unwrap();
    let same_plan = dry_run(&same).await;
    assert_eq!(
        same_plan
            .facts
            .sessions
            .iter()
            .filter(|session| session.harness == HarnessId::ClaudeCode)
            .count(),
        1
    );
    same.close();

    let collision_fixture = LegacyRoot::build(ConfigCase::Valid).unwrap();
    collision_fixture
        .duplicate_claude_session("locked")
        .unwrap();
    let collision =
        InProcess::open(config(&collision_fixture, UpdatePolicy::SelfUpdating)).unwrap();
    let first = dry_run(&collision).await;
    let second = dry_run(&collision).await;
    assert_eq!(first, second);
    let claude = first
        .facts
        .sessions
        .iter()
        .filter(|session| session.harness == HarnessId::ClaudeCode)
        .collect::<Vec<_>>();
    assert_eq!(claude.len(), 2);
    assert_eq!(claude[0].workspace, "locked");
    assert_eq!(claude[0].verdict, CutoverVerdict::Adopt);
    assert_eq!(claude[1].workspace, "schubert");
    assert_eq!(
        claude[1].verdict,
        CutoverVerdict::Skip {
            reason: CutoverSkipReason::SessionCollision,
        }
    );
    collision.close();
}

/// Refuses a stale fingerprint before writing and repeats a completed plan safely.
#[tokio::test]
async fn apply_checks_the_exact_rescan_and_a_repeat_is_idempotent() {
    let fixture = LegacyRoot::build(ConfigCase::Valid).unwrap();
    fs::create_dir(fixture.places.root.join("worktrees")).unwrap();
    let daemon = InProcess::open(config(&fixture, UpdatePolicy::SelfUpdating)).unwrap();
    let reviewed = dry_run(&daemon).await;
    fs::write(
        &fixture.config,
        b"{\"schemaVersion\":1,\"app\":{\"general\":{\"language\":\"fr\"}}}\n",
    )
    .unwrap();
    let before_refusal = fixture.manifest().unwrap();

    let stale = daemon
        .request(Request::Cutover(CutoverRequest::ApplyReview {
            confirmed_root: fixture.places.root.clone(),
            fingerprint: reviewed.fingerprint,
        }))
        .await;
    let Err(Failure::Cutover(CutoverFailure::StalePlan { expected, actual })) = stale else {
        panic!("stale apply answered {stale:?}");
    };
    assert_eq!(expected, reviewed.fingerprint);
    assert_ne!(actual, expected);
    assert_eq!(
        before_refusal.changes_outside(&fixture.manifest().unwrap(), &[]),
        Vec::<PathBuf>::new()
    );

    fs::copy(&fixture.valid_config, &fixture.config).unwrap();
    let plan = dry_run(&daemon).await;
    let before_apply = fixture.manifest().unwrap();
    let applied = daemon
        .request(Request::Cutover(CutoverRequest::ApplyReview {
            confirmed_root: fixture.places.root.clone(),
            fingerprint: plan.fingerprint,
        }))
        .await
        .unwrap();
    assert!(matches!(
        applied,
        Response::Cutover(CutoverResponse::Applied {
            adopted_projects: 3,
            adopted_workspaces: 5,
            adopted_sessions: 3,
            ..
        })
    ));
    let mut allowed = vec![
        fixture
            .places
            .data_dir
            .strip_prefix(fixture.top())
            .unwrap()
            .to_owned(),
    ];
    if cfg!(target_os = "macos") {
        allowed.push(
            config(&fixture, UpdatePolicy::SelfUpdating)
                .places
                .config_dir
                .strip_prefix(fixture.top())
                .unwrap()
                .to_owned(),
        );
    }
    assert_eq!(
        before_apply.changes_outside(&fixture.manifest().unwrap(), &allowed),
        Vec::<PathBuf>::new()
    );

    assert_eq!(
        fs::read(&fixture.config).unwrap(),
        fs::read(&fixture.valid_config).unwrap()
    );

    let repeat = dry_run(&daemon).await;
    let repeated = daemon
        .request(Request::Cutover(CutoverRequest::ApplyReview {
            confirmed_root: fixture.places.root.clone(),
            fingerprint: repeat.fingerprint,
        }))
        .await
        .unwrap();
    assert!(matches!(
        repeated,
        Response::Cutover(CutoverResponse::Applied {
            adopted_projects: 0,
            adopted_workspaces: 0,
            adopted_sessions: 0,
            ..
        })
    ));
    daemon.close();
}

/// The names of the entries of `folder`, none when it is missing.
fn names(folder: &Path) -> BTreeSet<OsString> {
    fs::read_dir(folder)
        .into_iter()
        .flatten()
        .map(|entry| entry.unwrap().file_name())
        .collect()
}

/// Cuts a Workspace of `project` from its default branch.
async fn cut(daemon: &InProcess, project: ProjectId) {
    daemon
        .request(Request::CreateWorkspace(ensemblr_protocol::NewWorkspace {
            id: None,
            project,
            source: ensemblr_protocol::SourceRequest::DefaultBranch,
            base: None,
            name: None,
            prompt: None,
        }))
        .await
        .unwrap();
}

/// Alpha's folder under `workspaces/` holds its own 0.2 worktrees, and
/// `workspaces/demo/` one of Gamma's, which is archived before a `demo`
/// Project turns up.
#[tokio::test]
async fn a_cutover_keeps_a_projects_own_folder_and_a_folder_a_restore_returns_to() {
    let fixture = LegacyRoot::build(ConfigCase::Valid).unwrap();
    let workspaces = fixture.places.root.join("workspaces");
    let gamma = &fixture.repositories[2];
    let theirs = workspaces.join("demo/theirs");
    git_text(
        gamma,
        &[
            "worktree",
            "add",
            "--quiet",
            "-b",
            "theirs",
            theirs.to_str().unwrap(),
        ],
        fixture.command_environment(),
    )
    .unwrap();
    let daemon = InProcess::open(config(&fixture, UpdatePolicy::SelfUpdating)).unwrap();
    let plan = dry_run(&daemon).await;
    daemon
        .request(Request::Cutover(CutoverRequest::ApplyReview {
            confirmed_root: fixture.places.root.clone(),
            fingerprint: plan.fingerprint,
        }))
        .await
        .unwrap();
    let Response::Projects { projects } = daemon.request(Request::ListProjects).await.unwrap()
    else {
        panic!("ListProjects answered something else");
    };
    let alpha = projects
        .iter()
        .find(|project| project.name.as_str() == "alpha")
        .unwrap();
    let adopted = names(&workspaces.join("alpha"));

    cut(&daemon, alpha.id).await;

    assert_eq!(
        names(&workspaces.join("alpha"))
            .difference(&adopted)
            .count(),
        1
    );

    let Response::Workspaces { workspaces: listed } = daemon
        .request(Request::ListWorkspaces {
            project: None,
            archived: false,
        })
        .await
        .unwrap()
    else {
        panic!("ListWorkspaces answered something else");
    };
    let theirs = listed
        .iter()
        .find(|workspace| workspace.branch.as_str() == "theirs")
        .unwrap();
    daemon
        .request(Request::ArchiveWorkspace {
            workspace: theirs.id,
        })
        .await
        .unwrap();
    let _ = fs::remove_dir(workspaces.join("demo"));
    let demo = fixture.places.root.join("repos/demo");
    git_text(
        gamma,
        &["clone", "--quiet", ".", demo.to_str().unwrap()],
        fixture.command_environment(),
    )
    .unwrap();
    let Response::Project { project } = daemon
        .request(Request::AddProject { path: demo })
        .await
        .unwrap()
    else {
        panic!("AddProject answered something else");
    };

    cut(&daemon, project.id).await;

    assert_eq!(names(&workspaces.join("demo")), BTreeSet::new());
    assert_eq!(names(&workspaces.join("demo-2")).len(), 1);
    daemon.close();
}

/// Applies only one of two concurrent requests for the same reviewed plan.
#[tokio::test]
async fn simultaneous_apply_requests_are_serialized_around_the_rescan_and_writes() {
    let fixture = LegacyRoot::build(ConfigCase::Valid).unwrap();
    let daemon = InProcess::open(config(&fixture, UpdatePolicy::SelfUpdating)).unwrap();
    let plan = dry_run(&daemon).await;
    let request = Request::Cutover(CutoverRequest::ApplyReview {
        confirmed_root: fixture.places.root.clone(),
        fingerprint: plan.fingerprint,
    });

    let (one, two) = tokio::join!(daemon.request(request.clone()), daemon.request(request));
    let answers = [one, two];
    assert_eq!(
        answers
            .iter()
            .filter(|answer| matches!(
                answer,
                Ok(Response::Cutover(CutoverResponse::Applied {
                    adopted_projects: 3,
                    adopted_workspaces: 5,
                    adopted_sessions: 3,
                    ..
                }))
            ))
            .count(),
        1
    );
    assert_eq!(
        answers
            .iter()
            .filter(|answer| matches!(
                answer,
                Err(Failure::Cutover(CutoverFailure::StalePlan { .. }))
            ))
            .count(),
        1
    );
    daemon.close();
}

/// Refuses a changed workspace tree before writing cutover state.
#[tokio::test]
async fn apply_refuses_a_path_swap_before_any_daemon_write() {
    let fixture = LegacyRoot::build(ConfigCase::Valid).unwrap();
    let daemon = InProcess::open(config(&fixture, UpdatePolicy::SelfUpdating)).unwrap();
    let plan = dry_run(&daemon).await;
    let beta = fixture.places.root.join("repos/beta");
    let moved = fixture.top().join("moved-beta");
    fs::rename(&beta, &moved).unwrap();
    symlink(fixture.places.root.join("repos/alpha"), &beta).unwrap();
    let before = fixture.manifest().unwrap();

    assert!(matches!(
        daemon
            .request(Request::Cutover(CutoverRequest::ApplyReview {
                confirmed_root: fixture.places.root.clone(),
                fingerprint: plan.fingerprint,
            }))
            .await,
        Err(Failure::Cutover(CutoverFailure::StalePlan { .. }))
    ));
    assert_eq!(
        before.changes_outside(&fixture.manifest().unwrap(), &[]),
        Vec::<PathBuf>::new()
    );
    daemon.close();
}

/// Files that pause the fixture Git process on a chosen invocation.
struct GitBarrier {
    counter: PathBuf,
    armed: PathBuf,
    block_at: PathBuf,
    ready: PathBuf,
    release: PathBuf,
}

impl GitBarrier {
    /// Pauses the next run at its first Git invocation after the initial scan.
    fn arm_after_scan(&self) {
        let scan_calls = fs::read_to_string(&self.counter)
            .unwrap()
            .trim()
            .parse::<u64>()
            .unwrap();
        fs::write(&self.counter, "0\n").unwrap();
        fs::write(
            &self.block_at,
            format!("{}\n", scan_calls.saturating_add(1)),
        )
        .unwrap();
        fs::write(&self.armed, b"\n").unwrap();
    }

    /// Pauses the first Git command in the next scan.
    fn arm_for_review(&self) {
        fs::write(&self.counter, "0\n").unwrap();
        fs::write(&self.block_at, "1\n").unwrap();
        fs::write(&self.armed, b"\n").unwrap();
    }

    /// Waits for the armed Git command to pause.
    async fn wait(&self) {
        timeout(PATIENCE, async {
            while !self.ready.exists() {
                sleep(Duration::from_millis(10)).await;
            }
        })
        .await
        .unwrap();
    }
}

/// Stages the pause script in the given directory and returns the configured daemon and signal paths.
fn git_barrier(directory: &Path, mut config: Config) -> (Config, GitBarrier) {
    let counter = directory.join("count");
    let armed = directory.join("armed");
    let block_at = directory.join("block-at");
    let ready = directory.join("ready");
    let release = directory.join("release");
    let git = directory.join("git-barrier");
    write_executable(
        &git,
        r#"#!/bin/sh
set -eu
case "${1:-}" in --version|config) exec git "$@" ;; esac
count=0
if [ -f "$CUTOVER_GIT_COUNT" ]; then count=$(cat "$CUTOVER_GIT_COUNT"); fi
count=$((count + 1))
printf '%s\n' "$count" > "$CUTOVER_GIT_COUNT"
if [ -f "$CUTOVER_GIT_ARMED" ]; then
  target=$(cat "$CUTOVER_GIT_BLOCK_AT")
  if [ "$count" = "$target" ]; then
    : > "$CUTOVER_GIT_READY"
    while [ ! -f "$CUTOVER_GIT_RELEASE" ]; do sleep 0.01; done
  fi
fi
exec git "$@"
"#,
    );
    fs::write(&counter, "0\n").unwrap();
    config.git = git;
    config.git_env.extend([
        ("CUTOVER_GIT_COUNT".into(), counter.as_os_str().to_owned()),
        ("CUTOVER_GIT_ARMED".into(), armed.as_os_str().to_owned()),
        (
            "CUTOVER_GIT_BLOCK_AT".into(),
            block_at.as_os_str().to_owned(),
        ),
        ("CUTOVER_GIT_READY".into(), ready.as_os_str().to_owned()),
        ("CUTOVER_GIT_RELEASE".into(), release.as_os_str().to_owned()),
    ]);
    (
        config,
        GitBarrier {
            counter,
            armed,
            block_at,
            ready,
            release,
        },
    )
}

/// Lets a Settings save and decline complete even while the review is waiting on Git.
#[tokio::test]
async fn review_scan_does_not_block_settings_or_decline() {
    let fixture = LegacyRoot::build(ConfigCase::Valid).unwrap();
    let barrier = tempfile::tempdir().unwrap();
    let (config, signal) =
        git_barrier(barrier.path(), config(&fixture, UpdatePolicy::SelfUpdating));
    let daemon = InProcess::open(config).unwrap();
    signal.arm_for_review();
    let concurrent = async {
        signal.wait().await;
        let completed = timeout(PATIENCE, async {
            let saved = daemon.request(language_patch()).await;
            let declined = daemon
                .request(Request::Cutover(CutoverRequest::Decline))
                .await;
            (saved, declined)
        })
        .await;
        fs::write(&signal.release, b"\n").unwrap();
        let (saved, declined) = completed.unwrap();
        assert!(saved.is_ok());
        assert_eq!(declined, Ok(Response::Done));
    };
    let (plan, ()) = tokio::join!(review_selected(&daemon), concurrent);
    assert!(matches!(
        plan,
        Ok(Response::Cutover(CutoverResponse::Plan { .. }))
    ));
    daemon.close();
}

/// A stalled Project registration releases the Settings lock without a receipt.
#[tokio::test]
async fn project_discovery_timeout_releases_settings() {
    let fixture = LegacyRoot::build(ConfigCase::Valid).unwrap();
    let barrier = tempfile::tempdir().unwrap();
    let (mut config, signal) =
        git_barrier(barrier.path(), config(&fixture, UpdatePolicy::SelfUpdating));
    config.cutover_git_limit = HUNG_GIT_LIMIT;
    let receipt = config.places.data_dir.join("cutover-applied");
    let daemon = InProcess::open(config).unwrap();
    let plan = dry_run(&daemon).await;
    signal.arm_after_scan();
    let result = timeout(
        PATIENCE,
        daemon.request(Request::Cutover(CutoverRequest::ApplyReview {
            confirmed_root: fixture.places.root.clone(),
            fingerprint: plan.fingerprint,
        })),
    )
    .await;
    fs::write(&signal.release, b"\n").unwrap();
    assert!(signal.ready.exists());
    assert_eq!(
        result.unwrap(),
        Err(Failure::Cutover(CutoverFailure::Apply {
            detail: CutoverApplyProblem::Project
        }))
    );
    assert!(!receipt.exists());
    assert!(
        timeout(PATIENCE, daemon.request(language_patch()))
            .await
            .unwrap()
            .is_ok()
    );
    daemon.close();
}

/// Builds a valid Settings write for the fixture.
fn language_patch() -> Request {
    Request::Settings(ensemblr_protocol::settings::SettingsRequest::PatchConfig {
        changes: vec![ConfigChange {
            id: SettingId::Language,
            value: Some(serde_json::json!("fr")),
        }],
    })
}

/// A managed container made into a symlink during the scan is refused before any apply write.
#[tokio::test]
async fn apply_refuses_a_managed_folder_swapped_during_scan() {
    let fixture = LegacyRoot::build(ConfigCase::Valid).unwrap();
    let workspaces = fixture.places.root.join("workspaces");
    fs::rename(&workspaces, fixture.top().join("original-workspaces")).unwrap();
    fs::create_dir(&workspaces).unwrap();
    let barrier = tempfile::tempdir().unwrap();
    let (config, signal) =
        git_barrier(barrier.path(), config(&fixture, UpdatePolicy::SelfUpdating));
    let receipt = config.places.data_dir.join("cutover-applied");
    let daemon = InProcess::open(config).unwrap();
    let plan = dry_run(&daemon).await;
    assert_eq!(plan.facts.workspaces.as_slice(), &[]);
    signal.arm_for_review();
    let swapping = async {
        signal.wait().await;
        let moved = fixture.top().join("empty-workspaces");
        fs::rename(&workspaces, &moved).unwrap();
        symlink(&moved, &workspaces).unwrap();
        fs::write(&signal.release, b"\n").unwrap();
    };
    let request = Request::Cutover(CutoverRequest::ApplyReview {
        confirmed_root: fixture.places.root.clone(),
        fingerprint: plan.fingerprint,
    });
    let (answer, ()) = tokio::join!(daemon.request(request), swapping);
    assert_eq!(
        answer,
        Err(Failure::Cutover(CutoverFailure::UnsafeSource {
            path_problem: CutoverPathProblem::Symlink
        }))
    );
    assert!(!receipt.exists());
    daemon.close();
}

/// Installs config before record adoption and holds the Settings lock while revalidating records.
#[tokio::test]
async fn apply_revalidates_a_path_swap_after_the_fingerprint_rescan() {
    let fixture = LegacyRoot::build(ConfigCase::Valid).unwrap();
    fs::write(
        &fixture.config,
        br#"{
        "repositoryDefaults":{"scripts":{"setup":"fixture"}},
        "repositoryRules":[{"settings":{"unknownField":false,"branchPrefix":"old/"}}]
    }"#,
    )
    .unwrap();
    let barrier = tempfile::tempdir().unwrap();
    let mut daemon_config = config(&fixture, UpdatePolicy::SelfUpdating);
    daemon_config.places.config_dir = fixture.top().join("rust-config");
    let installed_config = daemon_config.places.config_file();
    let (daemon_config, signal) = git_barrier(barrier.path(), daemon_config);
    let daemon = InProcess::open(daemon_config).unwrap();
    let plan = dry_run(&daemon).await;
    signal.arm_after_scan();
    let request = Request::Cutover(CutoverRequest::ApplyReview {
        confirmed_root: fixture.places.root.clone(),
        fingerprint: plan.fingerprint,
    });
    let source = PathBuf::from(plan.facts.projects[0].source.as_str());
    let replacement = PathBuf::from(plan.facts.projects[1].source.as_str());
    let moved = fixture.top().join("moved-during-revalidation");

    let swapping = async {
        signal.wait().await;
        assert!(installed_config.is_file());
        assert!(
            timeout(Duration::from_millis(100), daemon.request(language_patch()))
                .await
                .is_err()
        );
        fs::rename(&source, &moved).unwrap();
        symlink(&replacement, &source).unwrap();
        let data_before = Manifest::capture(
            &fixture.places.data_dir,
            &[],
            &[],
            fixture.command_environment(),
        )
        .unwrap();
        fs::write(&signal.release, b"\n").unwrap();
        data_before
    };
    let (answer, data_before) = tokio::join!(daemon.request(request), swapping);

    assert_eq!(
        answer,
        Err(Failure::Cutover(CutoverFailure::Apply {
            detail: CutoverApplyProblem::Project,
        }))
    );
    let data_after = Manifest::capture(
        &fixture.places.data_dir,
        &[],
        &[],
        fixture.command_environment(),
    )
    .unwrap();
    assert_eq!(data_before, data_after);
    assert!(!fixture.places.data_dir.join("cutover-applied").exists());
    fs::remove_file(&source).unwrap();
    fs::rename(&moved, &source).unwrap();
    fs::remove_file(&signal.armed).unwrap();
    let retry = dry_run(&daemon).await;
    assert_eq!(
        retry.facts.config.kept,
        ["/repositoryDefaults", "/repositoryRules"]
    );
    assert_eq!(retry.facts.config.imported.as_slice(), &[]);
    assert_eq!(retry.facts.config.skipped.len(), 1);
    assert_eq!(
        retry.facts.config.skipped[0].pointer,
        "/repositoryRules/0/settings/unknownField"
    );
    assert_eq!(
        retry.facts.config.skipped[0].reason,
        ensemblr_core::cutover::CutoverConfigSkipReason::Invalid
    );
    assert!(matches!(
        daemon
            .request(Request::Cutover(CutoverRequest::ApplyReview {
                confirmed_root: fixture.places.root.clone(),
                fingerprint: retry.fingerprint,
            }))
            .await
            .unwrap(),
        Response::Cutover(CutoverResponse::Applied {
            adopted_projects: 3,
            adopted_workspaces: 5,
            adopted_sessions: 3,
            ..
        })
    ));
    daemon.close();
}

fn write_executable(path: &Path, script: &str) {
    fs::write(path, script).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

/// A desktop handshake claims once, and an empty successful apply suppresses future prompts.
#[tokio::test]
async fn review_is_offered_once_per_run_until_an_empty_plan_is_applied() {
    let fixture = LegacyRoot::build(ConfigCase::Valid).unwrap();
    for folder in ["repos", "workspaces"] {
        fs::rename(fixture.places.root.join(folder), fixture.top().join(folder)).unwrap();
    }
    fs::remove_file(&fixture.config).unwrap();
    let mut config = config(&fixture, UpdatePolicy::SelfUpdating);
    config.places.socket = fixture.top().join("d.sock");
    let daemon = Daemon::start(config.clone()).await.unwrap();
    let cli = Client::connect(daemon.socket(), "cutover test CLI")
        .await
        .unwrap();
    assert!(cli.take_cutover_review_pending().await.unwrap().is_none());
    let connect =
        || connect_or_start_for_desktop(&config.places, "cutover test UI", Path::new("/unused"));
    let (first, second) = tokio::join!(connect(), connect());
    let first = first.unwrap();
    let second = second.unwrap();
    assert_ne!(
        first.take_cutover_review_pending().await.unwrap().is_some(),
        second
            .take_cutover_review_pending()
            .await
            .unwrap()
            .is_some()
    );
    assert!(first.take_cutover_review_pending().await.unwrap().is_none());
    assert!(
        second
            .take_cutover_review_pending()
            .await
            .unwrap()
            .is_none()
    );
    let reconnect = connect().await.unwrap();
    assert!(
        reconnect
            .take_cutover_review_pending()
            .await
            .unwrap()
            .is_none()
    );
    daemon.shutdown().await;

    let daemon = Daemon::start(config.clone()).await.unwrap();
    assert!(
        connect()
            .await
            .unwrap()
            .take_cutover_review_pending()
            .await
            .unwrap()
            .is_some()
    );
    let cli = Client::connect(daemon.socket(), "cutover test CLI")
        .await
        .unwrap();
    let root = config.places.root.clone();
    let CutoverResponse::Plan { plan } = cli.review_cutover(Some(root.clone())).await.unwrap()
    else {
        panic!("expected a plan for the confirmed root");
    };
    assert_eq!(plan.facts.projects.as_slice(), &[]);
    assert_eq!(plan.facts.workspaces.as_slice(), &[]);
    cli.apply_cutover_review(root, plan.fingerprint)
        .await
        .unwrap();
    daemon.shutdown().await;

    let daemon = Daemon::start(config.clone()).await.unwrap();
    assert!(
        connect()
            .await
            .unwrap()
            .take_cutover_review_pending()
            .await
            .unwrap()
            .is_none()
    );
    daemon.shutdown().await;

    let alternate = fixture.top().join("alternate");
    fs::create_dir(&alternate).unwrap();
    let daemon = Daemon::start(config).await.unwrap();
    let client = Client::connect(daemon.socket(), "alternate-root UI")
        .await
        .unwrap();
    client.set_root(alternate).await.unwrap();
    assert!(client.claim_cutover_review().await.unwrap().is_some());
    daemon.shutdown().await;
}

/// Settings preserves the exact first legacy config even when both apps use its path.
#[tokio::test]
async fn settings_write_keeps_the_reviewed_legacy_input() {
    let fixture = LegacyRoot::build(ConfigCase::Valid).unwrap();
    let target = link_legacy_config_directory(&fixture);
    let mut config = config(&fixture, UpdatePolicy::SelfUpdating);
    config
        .places
        .config_dir
        .clone_from(&fixture.places.config_dir);
    config.places.socket = fixture.top().join("d.sock");
    let daemon = Daemon::start(config.clone()).await.unwrap();
    let client = Client::connect(daemon.socket(), "cutover test")
        .await
        .unwrap();
    let original = fs::read(&fixture.config).unwrap();
    let reviewed = review_plan(&client, fixture.places.root.clone()).await;
    assert!(reviewed.facts.config.shared);
    assert_eq!(
        Path::new(reviewed.facts.places.source_config.as_str()),
        target.canonicalize().unwrap()
    );
    assert_eq!(
        reviewed.facts.places.source_config,
        reviewed.facts.places.destination_config
    );
    assert_eq!(reviewed.facts.config.imported.as_slice(), &[]);
    assert!(!config.places.data_dir.join("electron-config.json").exists());
    for value in ["fr", "de"] {
        client
            .patch_config(vec![ConfigChange {
                id: SettingId::Language,
                value: Some(serde_json::json!(value)),
            }])
            .await
            .unwrap();
        assert_ne!(fs::read(target.join("config.json")).unwrap(), original);
        assert_eq!(fs::read_link(&fixture.places.config_dir).unwrap(), target);
        assert_eq!(
            review_plan(&client, fixture.places.root.clone()).await,
            reviewed
        );
    }
    assert_eq!(
        fs::read(config.places.data_dir.join("electron-config.json")).unwrap(),
        original
    );
    daemon.shutdown().await;

    let daemon = Daemon::start(config).await.unwrap();
    let client = Client::connect(daemon.socket(), "cutover test")
        .await
        .unwrap();
    assert_eq!(
        review_plan(&client, fixture.places.root.clone()).await,
        reviewed
    );
    daemon.shutdown().await;
}

/// Moves the fixture's legacy config directory and puts a symlink at its original path.
fn link_legacy_config_directory(fixture: &LegacyRoot) -> PathBuf {
    let target = fixture.top().join("legacy-config-target");
    fs::rename(&fixture.places.config_dir, &target).unwrap();
    symlink(&target, &fixture.places.config_dir).unwrap();
    target
}

/// A separate config can use a linked legacy directory, and a dangling link is empty.
#[tokio::test]
async fn review_follows_the_legacy_config_directory_alias() {
    for dangling in [false, true] {
        let fixture = LegacyRoot::build(ConfigCase::Valid).unwrap();
        let target = link_legacy_config_directory(&fixture);
        let real_target = target.canonicalize().unwrap();
        let original = fs::read(target.join("config.json")).unwrap();
        let mut config = config(&fixture, UpdatePolicy::SelfUpdating);
        config.places.config_dir = fixture.top().join("rust-config");
        if dangling {
            fs::rename(&target, fixture.top().join("saved-config")).unwrap();
        }
        let daemon = InProcess::open(config).unwrap();
        let plan = dry_run(&daemon).await;
        assert_eq!(
            Path::new(plan.facts.places.source_config.as_str()),
            real_target
        );
        assert_eq!(plan.facts.config.imported.is_empty(), dangling);
        let bytes = if dangling { &[][..] } else { &original };
        assert_eq!(
            plan.facts.config_digest,
            ensemblr_core::cutover::ConfigDigest::of(bytes)
        );
        daemon
            .request(Request::Cutover(CutoverRequest::ApplyReview {
                confirmed_root: fixture.places.root.clone(),
                fingerprint: plan.fingerprint,
            }))
            .await
            .unwrap();
        assert_eq!(fs::read_link(&fixture.places.config_dir).unwrap(), target);
        if dangling {
            assert!(!target.exists());
        } else {
            assert_eq!(fs::read(target.join("config.json")).unwrap(), original);
        }
        daemon.close();
    }
}

/// A valid config alone does not prompt, but Settings preserves it for manual review.
#[tokio::test]
async fn ordinary_settings_are_not_electron_evidence() {
    let temp = tempfile::tempdir().unwrap();
    let mut config = Config::new(Places::under(temp.path())).without_file_watching();
    config.harnesses = false;
    config.product = Product {
        channel: Channel::Release,
        update_policy: UpdatePolicy::SelfUpdating,
    };
    config.harness_homes.home = temp.path().join("home");
    config.places.config_dir = config.harness_homes.home.join(".config/ensemblr");
    config.places.socket = temp.path().join("d.sock");
    fs::create_dir_all(&config.places.config_dir).unwrap();
    fs::write(config.places.config_file(), br#"{"schemaVersion":1}"#).unwrap();

    let daemon = Daemon::start(config.clone()).await.unwrap();
    let client =
        connect_or_start_for_desktop(&config.places, "cutover test UI", Path::new("/unused"))
            .await
            .unwrap();
    assert!(
        client
            .take_cutover_review_pending()
            .await
            .unwrap()
            .is_none()
    );
    client
        .patch_config(vec![ConfigChange {
            id: SettingId::Language,
            value: Some(serde_json::json!("fr")),
        }])
        .await
        .unwrap();
    assert_eq!(
        fs::read(config.places.data_dir.join("electron-config.json")).unwrap(),
        br#"{"schemaVersion":1}"#
    );
    daemon.shutdown().await;
}

/// Imports validated missing keys into the separate Rust config and retains existing values.
#[tokio::test]
async fn reviewed_settings_transfer_preserves_existing_values() {
    let fixture = LegacyRoot::build(ConfigCase::Valid).unwrap();
    fs::remove_file(&fixture.legacy_database_path).unwrap();
    fs::rename(&fixture.electron_dir, fixture.top().join("electron")).unwrap();
    fs::write(&fixture.config, br#"{"schemaVersion":1,"app":{"general":{"language":"fr"},"appearance":{"theme":"dark","terminalFontSize":999}},"ui":{"theme":"purple"},"old.option":true}"#).unwrap();
    let mut config = config(&fixture, UpdatePolicy::SelfUpdating);
    config.places.config_dir = fixture.top().join("rust-config");
    fs::create_dir(&config.places.config_dir).unwrap();
    let destination = config.places.config_file();
    fs::write(
        &destination,
        br#"{"schemaVersion":1,"app":{"general":{"language":"de"}}}"#,
    )
    .unwrap();
    let daemon = InProcess::open(config).unwrap();
    fs::set_permissions(&destination, fs::Permissions::from_mode(0o640)).unwrap();
    let plan = dry_run(&daemon).await;
    assert_eq!(
        plan.facts.config.imported,
        [ensemblr_core::cutover::CutoverConfigImport {
            pointer: "/app/appearance".to_owned(),
            value: serde_json::json!({"theme": "dark"}),
        }],
    );
    assert!(
        plan.facts
            .config
            .kept
            .contains(&"/app/general/language".to_owned())
    );
    assert_eq!(
        plan.facts
            .config
            .skipped
            .iter()
            .map(|entry| entry.pointer.as_str())
            .collect::<Vec<_>>(),
        [
            "/app/appearance/terminalFontSize",
            "/old.option",
            "/ui/theme"
        ]
    );
    daemon
        .request(Request::Cutover(CutoverRequest::ApplyReview {
            confirmed_root: fixture.places.root.clone(),
            fingerprint: plan.fingerprint,
        }))
        .await
        .unwrap();
    assert_eq!(
        fs::metadata(&destination).unwrap().permissions().mode() & 0o777,
        0o640
    );
    let settings: serde_json::Value =
        serde_json::from_slice(&fs::read(&destination).unwrap()).unwrap();
    assert_eq!(settings["app"]["general"]["language"], "de");
    assert_eq!(settings["app"]["appearance"]["theme"], "dark");
    assert!(
        settings["app"]["appearance"]
            .get("terminalFontSize")
            .is_none()
    );
    let newer = br#"{"schemaVersion":2}"#;
    fs::write(&destination, newer).unwrap();
    assert_eq!(
        review_selected(&daemon).await,
        Err(Failure::Cutover(CutoverFailure::Apply {
            detail: CutoverApplyProblem::Config
        }))
    );
    assert_eq!(fs::read(&destination).unwrap(), newer);
    daemon.close();
}

/// A linked shared config is snapshotted from the bytes Settings read.
#[tokio::test]
async fn settings_snapshot_does_not_change_a_symlink_target() {
    let fixture = LegacyRoot::build(ConfigCase::Valid).unwrap();
    let mut config = config(&fixture, UpdatePolicy::SelfUpdating);
    config
        .places
        .config_dir
        .clone_from(&fixture.places.config_dir);
    config.places.socket = fixture.top().join("d.sock");
    let target = fixture.top().join("original.json");
    fs::rename(&fixture.config, &target).unwrap();
    symlink(&target, &fixture.config).unwrap();
    let original = fs::read(&target).unwrap();
    let daemon = Daemon::start(config.clone()).await.unwrap();
    let client = Client::connect(daemon.socket(), "cutover").await.unwrap();
    client
        .patch_config(vec![ConfigChange {
            id: SettingId::Language,
            value: Some(serde_json::json!("fr")),
        }])
        .await
        .unwrap();
    assert_eq!(fs::read(&target).unwrap(), original);
    assert_eq!(
        fs::read(config.places.data_dir.join("electron-config.json")).unwrap(),
        original
    );
    assert_eq!(
        review_plan(&client, fixture.places.root.clone())
            .await
            .facts
            .config_digest,
        ensemblr_core::cutover::ConfigDigest::of(&original)
    );
    daemon.shutdown().await;
}

/// An unacknowledged claim is released on connection loss, and decline persists.
#[tokio::test]
async fn lost_claim_can_be_reclaimed_and_decline_survives_restart() {
    let fixture = LegacyRoot::build(ConfigCase::Valid).unwrap();
    let mut config = config(&fixture, UpdatePolicy::SelfUpdating);
    config.places.socket = fixture.top().join("d.sock");
    let daemon = Daemon::start(config.clone()).await.unwrap();
    let unread =
        connect_or_start_for_desktop(&config.places, "unread desktop offer", Path::new("/unused"))
            .await
            .unwrap();
    drop(unread);
    let desktop = |name| connect_or_start_for_desktop(&config.places, name, Path::new("/unused"));
    let first = desktop("first desktop").await.unwrap();
    assert!(first.take_cutover_review_pending().await.unwrap().is_some());
    let second = desktop("second desktop").await.unwrap();
    assert!(
        second
            .take_cutover_review_pending()
            .await
            .unwrap()
            .is_none()
    );
    drop(first);
    let claim = timeout(PATIENCE, async {
        loop {
            if let Some(claim) = second.take_cutover_review_pending().await.unwrap() {
                return claim;
            }
            sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
    second
        .acknowledge_cutover_review(claim.token)
        .await
        .unwrap();
    second.decline_cutover_review().await.unwrap();
    daemon.shutdown().await;
    let daemon = Daemon::start(config).await.unwrap();
    let client = Client::connect(daemon.socket(), "desktop").await.unwrap();
    assert!(client.claim_cutover_review().await.unwrap().is_none());
    assert!(
        client
            .review_cutover(Some(fixture.places.root.clone()))
            .await
            .is_ok()
    );
    daemon.shutdown().await;
}

/// A linked database, independent profile, and failed metadata each remain discoverable.
#[tokio::test]
async fn cutover_offer_distinguishes_evidence_from_metadata_errors() {
    let fixture = LegacyRoot::build(ConfigCase::Valid).unwrap();
    let mut config = config(&fixture, UpdatePolicy::SelfUpdating);
    config.places.socket = fixture.top().join("d.sock");
    let db = &fixture.legacy_database_path;
    let saved = fixture.top().join("saved.db");
    fs::rename(db, &saved).unwrap();
    let daemon = Daemon::start(config).await.unwrap();
    symlink(&saved, db).unwrap();
    assert!(
        claim_fixture_offer(&daemon)
            .await
            .evidence_problem
            .is_none()
    );
    fs::remove_file(db).unwrap();
    symlink(db, db).unwrap();
    assert_eq!(
        claim_fixture_offer(&daemon)
            .await
            .evidence_problem
            .unwrap()
            .path,
        *db
    );
    fs::remove_file(db).unwrap();

    if cfg!(target_os = "macos") {
        let profile = fixture
            .places
            .home
            .join("Library/Application Support/Ensemblr/Local Storage");
        fs::create_dir_all(profile).unwrap();
        let client = Client::connect(daemon.socket(), "cutover").await.unwrap();
        assert!(client.claim_cutover_review().await.unwrap().is_none());
    } else {
        fs::create_dir_all(fixture.electron_dir.join("Local Storage")).unwrap();
        assert!(
            claim_fixture_offer(&daemon)
                .await
                .evidence_problem
                .is_none()
        );
    }
    daemon.shutdown().await;
}

/// Claims and releases a fixture daemon's offer using a dedicated connection.
async fn claim_fixture_offer(daemon: &Daemon) -> ensemblr_client::CutoverOffer {
    let client = Client::connect(daemon.socket(), "cutover").await.unwrap();
    timeout(PATIENCE, async {
        loop {
            if let Some(offer) = client.claim_cutover_review().await.unwrap() {
                return offer.offer;
            }
            sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap()
}

/// Oversized legacy JSON remains writable through Settings and is rejected only when scanned.
#[tokio::test]
async fn large_snapshot_does_not_block_settings() {
    let fixture = LegacyRoot::build(ConfigCase::Valid).unwrap();
    let mut config = config(&fixture, UpdatePolicy::SelfUpdating);
    config
        .places
        .config_dir
        .clone_from(&fixture.places.config_dir);
    config.places.socket = fixture.top().join("d.sock");
    let mut original = br#"{"schemaVersion":1}"#.to_vec();
    original.resize(1024 * 1024 + 1, b' ');
    fs::write(&fixture.config, &original).unwrap();
    let daemon = Daemon::start(config.clone()).await.unwrap();
    let client = Client::connect(daemon.socket(), "cutover").await.unwrap();
    client
        .patch_config(vec![ConfigChange {
            id: SettingId::Language,
            value: Some(serde_json::json!("fr")),
        }])
        .await
        .unwrap();
    assert_eq!(
        fs::read(config.places.data_dir.join("electron-config.json")).unwrap(),
        original
    );
    assert!(matches!(
        client
            .review_cutover(Some(fixture.places.root.clone()))
            .await,
        Err(ensemblr_client::ClientError::Daemon(Failure::Cutover(
            CutoverFailure::Scan {
                detail: CutoverScanProblem::ResourceLimit {
                    resource: CutoverResource::ConfigBytes
                }
            }
        )))
    ));
    daemon.shutdown().await;
}

/// Applies the default legacy root and leaves its Concierge folder alone after restart.
#[tokio::test]
async fn default_cutover_root_survives_restart() {
    let fixture = LegacyRoot::build(ConfigCase::Valid).unwrap();
    let mut config = config(&fixture, UpdatePolicy::SelfUpdating);
    config.places.socket = fixture.top().join("d.sock");
    let root = fixture.places.root.canonicalize().unwrap();
    let daemon = Daemon::start(config.clone()).await.unwrap();
    let client = Client::connect(daemon.socket(), "cutover").await.unwrap();
    assert!(matches!(
        client.check_root(root.clone()).await.unwrap(),
        RootVerdict::Shared { .. }
    ));
    let plan = review_plan(&client, root.clone()).await;
    assert_ne!(plan.facts.workspaces.as_slice(), &[]);
    client
        .apply_cutover_review(root.clone(), plan.fingerprint)
        .await
        .unwrap();
    daemon.shutdown().await;

    let daemon = Daemon::start(config).await.unwrap();
    let client = Client::connect(daemon.socket(), "cutover").await.unwrap();
    assert_eq!(client.status().await.unwrap().places.root, root);
    assert!(client.claim_cutover_review().await.unwrap().is_none());
    assert_eq!(
        fs::read(root.join("concierge/keep.txt")).unwrap(),
        b"Concierge data\n"
    );
    daemon.shutdown().await;
}

/// A confirmed root survives restart and owns the next Workspace.
#[tokio::test]
async fn confirmed_cutover_root_survives_restart() {
    let fixture = LegacyRoot::build(ConfigCase::Valid).unwrap();
    fs::write(
        &fixture.config,
        br#"{"repositoryDefaults":{"scripts":{"setup":"printf '%s' \"$ENSEMBLR_ROOT_PATH\" > cutover-root"}}}"#,
    )
    .unwrap();
    let mut config = config(&fixture, UpdatePolicy::SelfUpdating);
    config.places.root = fixture.top().join("old-root");
    config.places.socket = fixture.top().join("d.sock");
    let root = fixture.places.root.canonicalize().unwrap();
    let extra = root.join("keep.txt");
    fs::write(&extra, b"unmanaged user file").unwrap();
    let daemon = Daemon::start(config.clone()).await.unwrap();
    let client = Client::connect(daemon.socket(), "cutover").await.unwrap();
    let plan = review_plan(&client, root.clone()).await;
    client
        .apply_cutover_review(root.clone(), plan.fingerprint)
        .await
        .unwrap();
    assert_eq!(
        client.subscribe_config().await.unwrap().current().root.path,
        root
    );
    daemon.shutdown().await;

    let daemon = Daemon::start(config).await.unwrap();
    let client = Client::connect(daemon.socket(), "cutover").await.unwrap();
    assert_eq!(
        client.subscribe_config().await.unwrap().current().root.path,
        root
    );
    assert_eq!(client.status().await.unwrap().places.root, root);
    assert!(client.claim_cutover_review().await.unwrap().is_none());
    let project = client
        .list_projects()
        .await
        .unwrap()
        .into_iter()
        .find(|project| project.path.ends_with("repos/beta"))
        .unwrap()
        .id;
    let workspace = client
        .create_workspace(ensemblr_protocol::NewWorkspace {
            id: None,
            project,
            source: ensemblr_protocol::SourceRequest::DefaultBranch,
            base: None,
            name: Some("after-cutover".to_owned()),
            prompt: None,
        })
        .await
        .unwrap();
    let detail = client
        .subscribe_workspace(workspace.summary.id)
        .await
        .unwrap();
    let path = &detail.detail().path;
    assert!(path.starts_with(root.join("workspaces")));
    let written = path.join("cutover-root");
    let reported = timeout(PATIENCE, async {
        loop {
            if let Ok(text) = fs::read_to_string(&written)
                && !text.is_empty()
            {
                return text;
            }
            sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
    assert_eq!(PathBuf::from(reported), root);
    assert_eq!(fs::read(extra).unwrap(), b"unmanaged user file");
    assert_eq!(
        fs::read(root.join("concierge/keep.txt")).unwrap(),
        b"Concierge data\n"
    );
    daemon.shutdown().await;
}

/// Requests a plan from the public review endpoint for an explicit fixture root.
async fn review_plan(client: &Client, root: PathBuf) -> ensemblr_core::cutover::CutoverPlan {
    let CutoverResponse::Plan { plan } = client.review_cutover(Some(root)).await.unwrap() else {
        panic!("expected a reviewed cutover plan");
    };
    plan
}

/// Applies a linked legacy config before any Settings write, leaving its target intact.
#[tokio::test]
async fn separate_cutover_config_can_link_to_a_regular_file() {
    let fixture = LegacyRoot::build(ConfigCase::Valid).unwrap();
    let mut config = config(&fixture, UpdatePolicy::SelfUpdating);
    config.places.socket = fixture.top().join("d.sock");
    config.places.config_dir = fixture.top().join("rust-config");
    let target = fixture.top().join("original.json");
    fs::rename(&fixture.config, &target).unwrap();
    symlink(&target, &fixture.config).unwrap();
    let before = br#"{"environment":{"EXAMPLE":"one"}}"#;
    fs::write(&target, before).unwrap();
    let root = fixture.places.root.clone();
    let daemon = Daemon::start(config.clone()).await.unwrap();
    let client = Client::connect(daemon.socket(), "cutover").await.unwrap();
    let plan = review_plan(&client, root.clone()).await;
    assert_eq!(
        plan.facts.config_digest,
        ensemblr_core::cutover::ConfigDigest::of(before)
    );
    let after = br#"{"environment":{"EXAMPLE":"two"}}"#;
    fs::write(&target, after).unwrap();
    let refreshed = review_plan(&client, root.clone()).await;
    assert_eq!(refreshed.facts.config.imported, plan.facts.config.imported);
    assert_ne!(refreshed.fingerprint, plan.fingerprint);
    client
        .apply_cutover_review(root, refreshed.fingerprint)
        .await
        .unwrap();
    assert!(config.places.config_file().is_file());
    assert_eq!(fs::read(&target).unwrap(), after);
    assert_eq!(fs::read_link(&fixture.config).unwrap(), target);
    daemon.shutdown().await;
}

/// A new config containing environment values is installed with a private mode.
#[tokio::test]
async fn cutover_creates_new_config_with_private_mode() {
    let fixture = LegacyRoot::build(ConfigCase::Valid).unwrap();
    fs::write(
        &fixture.config,
        br#"{"environment":{"EXAMPLE":"fixture value"}}"#,
    )
    .unwrap();
    let mut config = config(&fixture, UpdatePolicy::SelfUpdating);
    config.places.config_dir = fixture.top().join("rust-config");
    config.places.socket = fixture.top().join("d.sock");
    let root = fixture.places.root.clone();
    let daemon = Daemon::start(config.clone()).await.unwrap();
    let client = Client::connect(daemon.socket(), "cutover").await.unwrap();
    let plan = review_plan(&client, root.clone()).await;
    client
        .apply_cutover_review(root, plan.fingerprint)
        .await
        .unwrap();
    assert_eq!(
        fs::metadata(config.places.config_file())
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o600
    );
    daemon.shutdown().await;
}

/// An I/O error between root and config leaves adoption pending for the next review.
#[tokio::test]
async fn cutover_config_write_failure_keeps_all_records_pending() {
    let fixture = LegacyRoot::build(ConfigCase::Valid).unwrap();
    let mut config = config(&fixture, UpdatePolicy::SelfUpdating);
    config.places.root = fixture.top().join("old-root");
    config.places.config_dir = fixture.top().join("rust-config");
    config.places.socket = fixture.top().join("d.sock");
    let root = fixture.places.root.canonicalize().unwrap();
    let daemon = Daemon::start(config.clone()).await.unwrap();
    let client = Client::connect(daemon.socket(), "cutover").await.unwrap();
    let plan = review_plan(&client, root.clone()).await;
    fs::write(config.places.config_file(), br#"{"schemaVersion":1}"#).unwrap();
    assert!(matches!(
        client
            .apply_cutover_review(root.clone(), plan.fingerprint)
            .await,
        Err(ensemblr_client::ClientError::Daemon(Failure::Cutover(
            CutoverFailure::StalePlan { .. }
        )))
    ));
    assert_eq!(
        client.status().await.unwrap().places.root,
        config.places.root
    );
    assert_eq!(client.list_projects().await.unwrap().as_slice(), &[]);
    fs::remove_file(config.places.config_file()).unwrap();
    fs::set_permissions(&config.places.config_dir, fs::Permissions::from_mode(0o500)).unwrap();
    let apply = client
        .apply_cutover_review(root.clone(), plan.fingerprint)
        .await;
    fs::set_permissions(&config.places.config_dir, fs::Permissions::from_mode(0o700)).unwrap();
    assert!(matches!(
        apply,
        Err(ensemblr_client::ClientError::Daemon(Failure::Cutover(
            CutoverFailure::Apply {
                detail: CutoverApplyProblem::Config
            }
        )))
    ));
    assert!(!config.places.config_file().exists());
    assert!(!config.places.data_dir.join("cutover-applied").exists());
    assert_eq!(client.list_projects().await.unwrap().as_slice(), &[]);
    assert_eq!(
        client.subscribe_config().await.unwrap().current().root.path,
        root
    );
    daemon.shutdown().await;
    let daemon = Daemon::start(config).await.unwrap();
    let client = Client::connect(daemon.socket(), "cutover retry")
        .await
        .unwrap();
    assert_eq!(client.status().await.unwrap().places.root, root);
    assert!(client.claim_cutover_review().await.unwrap().is_some());
    let review = review_plan(&client, root.clone()).await;
    assert!(matches!(
        client
            .apply_cutover_review(root, review.fingerprint)
            .await
            .unwrap(),
        CutoverResponse::Applied {
            adopted_projects: 3,
            adopted_workspaces: 5,
            ..
        }
    ));
    daemon.shutdown().await;
}

/// A receipt write failure leaves the selected root and completed adoptions safe to retry.
#[tokio::test]
async fn cutover_receipt_failure_retries_without_duplicate_records() {
    let fixture = LegacyRoot::build(ConfigCase::Valid).unwrap();
    let mut config = config(&fixture, UpdatePolicy::SelfUpdating);
    config.places.root = fixture.top().join("old-root");
    config.places.config_dir = fixture.top().join("rust-config");
    config.places.socket = fixture.top().join("d.sock");
    let root = fixture.places.root.canonicalize().unwrap();
    let daemon = Daemon::start(config.clone()).await.unwrap();
    let client = Client::connect(daemon.socket(), "cutover").await.unwrap();
    let plan = review_plan(&client, root.clone()).await;
    let receipt = config.places.data_dir.join("cutover-applied");
    fs::create_dir(&receipt).unwrap();
    assert!(matches!(
        client
            .apply_cutover_review(root.clone(), plan.fingerprint)
            .await,
        Err(ensemblr_client::ClientError::Daemon(Failure::Cutover(
            CutoverFailure::Apply {
                detail: CutoverApplyProblem::Receipt
            }
        )))
    ));
    fs::remove_dir(&receipt).unwrap();
    assert!(config.places.config_file().is_file());
    assert_eq!(client.list_projects().await.unwrap().len(), 3);
    assert_eq!(client.list_workspaces(None, false).await.unwrap().len(), 5);
    assert_eq!(
        client.subscribe_config().await.unwrap().current().root.path,
        root
    );
    daemon.shutdown().await;

    let daemon = Daemon::start(config).await.unwrap();
    let client = Client::connect(daemon.socket(), "cutover retry")
        .await
        .unwrap();
    assert!(client.claim_cutover_review().await.unwrap().is_some());
    let review = review_plan(&client, root.clone()).await;
    assert!(matches!(
        client
            .apply_cutover_review(root, review.fingerprint)
            .await
            .unwrap(),
        CutoverResponse::Applied {
            adopted_projects: 0,
            adopted_workspaces: 0,
            adopted_sessions: 0,
            ..
        }
    ));
    assert!(receipt.is_file());
    daemon.shutdown().await;
}

/// Reconnects after a claim, with and without a second desktop taking over.
#[tokio::test]
async fn cutover_acknowledgement_respects_the_claim_token_after_disconnect() {
    let fixture = LegacyRoot::build(ConfigCase::Valid).unwrap();
    let mut config = config(&fixture, UpdatePolicy::SelfUpdating);
    config.places.socket = fixture.top().join("d.sock");
    let daemon = Daemon::start(config.clone()).await.unwrap();
    let first = Client::connect(daemon.socket(), "desktop one")
        .await
        .unwrap();
    let first_claim = first.claim_cutover_review().await.unwrap().unwrap();
    drop(first);
    let reconnect = Client::connect(daemon.socket(), "desktop one again")
        .await
        .unwrap();
    reconnect
        .acknowledge_cutover_review(first_claim.token.clone())
        .await
        .unwrap();
    reconnect
        .acknowledge_cutover_review(first_claim.token)
        .await
        .unwrap();
    assert!(reconnect.claim_cutover_review().await.unwrap().is_none());
    daemon.shutdown().await;

    let daemon = Daemon::start(config).await.unwrap();
    let first = Client::connect(daemon.socket(), "desktop one")
        .await
        .unwrap();
    let first_claim = first.claim_cutover_review().await.unwrap().unwrap();
    drop(first);
    let second = Client::connect(daemon.socket(), "desktop two")
        .await
        .unwrap();
    let second_claim = timeout(PATIENCE, async {
        loop {
            if let Some(claim) = second.claim_cutover_review().await.unwrap() {
                return claim;
            }
            sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
    let reconnect = Client::connect(daemon.socket(), "desktop one again")
        .await
        .unwrap();
    assert!(matches!(
        reconnect
            .acknowledge_cutover_review(first_claim.token)
            .await,
        Err(ensemblr_client::ClientError::Daemon(Failure::Cutover(
            CutoverFailure::ClaimRefused
        )))
    ));
    second
        .acknowledge_cutover_review(second_claim.token)
        .await
        .unwrap();
    daemon.shutdown().await;
}

/// Both committed decisions invalidate tokens held by another desktop connection.
#[tokio::test]
async fn cutover_decisions_invalidate_claims() {
    for decline in [false, true] {
        let fixture = LegacyRoot::build(ConfigCase::Valid).unwrap();
        let mut config = config(&fixture, UpdatePolicy::SelfUpdating);
        config.places.socket = fixture.top().join("d.sock");
        let daemon = Daemon::start(config).await.unwrap();
        let desktop = Client::connect(daemon.socket(), "desktop").await.unwrap();
        let other = Client::connect(daemon.socket(), "other client")
            .await
            .unwrap();
        let claim = desktop.claim_cutover_review().await.unwrap().unwrap();
        if decline {
            other.decline_cutover_review().await.unwrap();
        } else {
            let root = claim.offer.suggested_root;
            let plan = review_plan(&other, root.clone()).await;
            other
                .apply_cutover_review(root, plan.fingerprint)
                .await
                .unwrap();
        }
        assert_claim_refused(&desktop, claim.token).await;
        assert!(other.claim_cutover_review().await.unwrap().is_none());
        daemon.shutdown().await;
    }
}

/// A replacement directory at the same root path cannot acknowledge the old claim.
#[tokio::test]
async fn replaced_root_refuses_acknowledgement() {
    let fixture = LegacyRoot::build(ConfigCase::Valid).unwrap();
    let mut config = config(&fixture, UpdatePolicy::SelfUpdating);
    config.places.socket = fixture.top().join("d.sock");
    let daemon = Daemon::start(config).await.unwrap();
    let desktop = Client::connect(daemon.socket(), "desktop").await.unwrap();
    let claim = desktop.claim_cutover_review().await.unwrap().unwrap();
    let root = claim.offer.suggested_root;
    fs::rename(&root, fixture.top().join("other-root")).unwrap();
    fs::create_dir(&root).unwrap();
    assert_claim_refused(&desktop, claim.token).await;
    let replacement = desktop.claim_cutover_review().await.unwrap().unwrap();
    desktop
        .acknowledge_cutover_review(replacement.token)
        .await
        .unwrap();
    daemon.shutdown().await;
}

/// Checks the public client's typed refusal for an invalidated token.
async fn assert_claim_refused(client: &Client, token: String) {
    assert!(matches!(
        client.acknowledge_cutover_review(token).await,
        Err(ensemblr_client::ClientError::Daemon(Failure::Cutover(
            CutoverFailure::ClaimRefused
        )))
    ));
}

/// Recreating a missing path preserves its one-time offer before or after acknowledgement.
#[tokio::test]
async fn creating_a_missing_root_does_not_reopen_its_offer() {
    for create_before_ack in [true, false] {
        let fixture = LegacyRoot::build(ConfigCase::Valid).unwrap();
        let mut config = config(&fixture, UpdatePolicy::SelfUpdating);
        config.places.root = fixture.top().join("missing-root");
        config.places.socket = fixture.top().join("d.sock");
        let daemon = Daemon::start(config).await.unwrap();
        let client = Client::connect(daemon.socket(), "desktop").await.unwrap();
        let claim = client.claim_cutover_review().await.unwrap().unwrap();
        let root = claim.offer.suggested_root;
        assert!(!root.exists());
        if create_before_ack {
            fs::create_dir(&root).unwrap();
        }
        client
            .acknowledge_cutover_review(claim.token.clone())
            .await
            .unwrap();
        if !create_before_ack {
            fs::create_dir(&root).unwrap();
        }
        assert!(client.claim_cutover_review().await.unwrap().is_none());
        fs::rename(&root, fixture.top().join("saved-root")).unwrap();
        fs::create_dir(&root).unwrap();
        assert_claim_refused(&client, claim.token).await;
        daemon.shutdown().await;
    }
}

/// Waits for the daemon's root setup check to pass for `root`.
async fn assert_root_setup_passes(client: &Client, root: &Path) {
    use ensemblr_core::setup::Fact;

    let mut setup = client.subscribe_setup().await.unwrap();
    let passed = |report: &ensemblr_core::setup::SetupReport| {
        report.checks.iter().any(|check| {
            check.id == CheckId::Root
                && check.state == CheckState::Passed
                && check.facts.contains(&Fact::Path(root.to_owned()))
        })
    };
    let mut report = setup.current().clone();
    timeout(PATIENCE, async {
        while !passed(&report) {
            if let Followed::Changed(now) | Followed::Resubscribed(now) =
                setup.next().await.unwrap()
            {
                report = now;
            }
        }
    })
    .await
    .unwrap_or_else(|_| panic!("the migrated root never passed setup: {report:?}"));
}

/// Refuses a replacement directory at the same path even when both plans are empty.
#[tokio::test]
async fn apply_refuses_a_root_replaced_since_review() {
    let fixture = LegacyRoot::build(ConfigCase::Valid).unwrap();
    let mut config = config(&fixture, UpdatePolicy::SelfUpdating);
    config.places.socket = fixture.top().join("d.sock");
    let root = fixture.top().join("confirmed");
    fs::create_dir(&root).unwrap();
    let daemon = Daemon::start(config.clone()).await.unwrap();
    let client = Client::connect(daemon.socket(), "cutover").await.unwrap();
    let reviewed = review_plan(&client, root.clone()).await;
    fs::rename(&root, fixture.top().join("first-dir")).unwrap();
    fs::create_dir(&root).unwrap();
    assert!(matches!(
        client
            .apply_cutover_review(root.clone(), reviewed.fingerprint)
            .await,
        Err(ensemblr_client::ClientError::Daemon(Failure::Cutover(
            CutoverFailure::StalePlan { .. }
        )))
    ));
    assert!(!config.places.data_dir.join("cutover-applied").exists());
    let replacement = review_plan(&client, root.clone()).await;
    assert_ne!(
        reviewed.facts.root_identity,
        replacement.facts.root_identity
    );
    client
        .apply_cutover_review(root.clone(), replacement.fingerprint)
        .await
        .unwrap();
    let receipt: serde_json::Value =
        serde_json::from_slice(&fs::read(config.places.data_dir.join("cutover-applied")).unwrap())
            .unwrap();
    assert_eq!(
        receipt["root_identity"],
        serde_json::to_value(replacement.facts.root_identity).unwrap()
    );
    fs::rename(&root, fixture.top().join("second-dir")).unwrap();
    fs::create_dir(&root).unwrap();
    assert!(client.claim_cutover_review().await.unwrap().is_none());
    daemon.shutdown().await;
}

/// The public client can distinguish a missing suggested root from an empty confirmed root.
#[tokio::test]
async fn public_cutover_review_requires_root_confirmation_even_when_empty() {
    let fixture = LegacyRoot::build(ConfigCase::Valid).unwrap();
    let mut config = config(&fixture, UpdatePolicy::SelfUpdating);
    config.places.socket = fixture.top().join("d.sock");
    config.places.root = fixture.top().join("old-root");
    let root = config.places.root.clone();
    let daemon = Daemon::start(config.clone()).await.unwrap();
    let client = Client::connect(daemon.socket(), "cutover").await.unwrap();
    let choice = CutoverResponse::ChooseRoot {
        suggested_root: root.clone(),
    };
    assert_eq!(client.review_cutover(None).await.unwrap(), choice);
    assert_eq!(
        client.review_cutover(Some(root.clone())).await.unwrap(),
        choice
    );
    fs::create_dir(&root).unwrap();
    let root = root.canonicalize().unwrap();
    fs::write(root.join("keep.txt"), b"user file").unwrap();
    assert!(matches!(
        client.check_root(root.clone()).await.unwrap(),
        RootVerdict::Refused {
            problem: RootProblem::UnmanagedContent { .. }
        }
    ));
    assert_eq!(client.review_cutover(None).await.unwrap(), choice);
    assert!(!config.places.data_dir.join("cutover-applied").exists());
    let plan = review_plan(&client, root.clone()).await;
    assert_eq!(plan.facts.workspaces.as_slice(), &[]);
    client
        .apply_cutover_review(root.clone(), plan.fingerprint)
        .await
        .unwrap();
    assert!(config.places.data_dir.join("cutover-applied").is_file());
    assert_root_setup_passes(&client, &root).await;
    assert!(client.set_root(root.clone()).await.is_err());
    daemon.shutdown().await;
    let daemon = Daemon::start(config).await.unwrap();
    let client = Client::connect(daemon.socket(), "cutover restart")
        .await
        .unwrap();
    assert_root_setup_passes(&client, &root).await;
    daemon.shutdown().await;
}

/// Starts an isolated copy of this test process to exercise an environment-fixed root.
#[test]
fn cutover_refuses_to_switch_an_environment_root() {
    let fixture = LegacyRoot::build(ConfigCase::Valid).unwrap();
    let output = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--ignored",
            "--exact",
            "cutover::environment_root_cutover_fixture",
        ])
        .env("ENSEMBLR_ROOT", &fixture.places.root)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stdout)
    );
}

/// Runs the root collision scenario in a process with the fixture environment set.
#[tokio::test]
#[ignore = "run by cutover_refuses_to_switch_an_environment_root"]
async fn environment_root_cutover_fixture() {
    let fixture = LegacyRoot::build(ConfigCase::Valid).unwrap();
    let mut config = config(&fixture, UpdatePolicy::SelfUpdating);
    config.places.socket = fixture.top().join("d.sock");
    let fixed = config.places.root.canonicalize().unwrap();
    config.places.root.clone_from(&fixed);
    fs::write(fixed.join("keep.txt"), b"user file").unwrap();
    let other = fixture.top().join("another-root");
    fs::create_dir(&other).unwrap();
    let daemon = Daemon::start(config.clone()).await.unwrap();
    let client = Client::connect(daemon.socket(), "cutover").await.unwrap();
    let review = review_plan(&client, fixed.clone()).await;
    let refusal =
        Failure::Settings(ensemblr_protocol::settings::SettingsFailure::RootFromEnvironment);
    for response in [
        client.review_cutover(Some(other.clone())).await,
        client.apply_cutover_review(other, review.fingerprint).await,
    ] {
        assert!(
            matches!(response, Err(ensemblr_client::ClientError::Daemon(error)) if error == refusal)
        );
    }
    assert_eq!(client.list_projects().await.unwrap().as_slice(), &[]);
    assert!(!config.places.data_dir.join("cutover-applied").exists());
    client
        .apply_cutover_review(fixed.clone(), review.fingerprint)
        .await
        .unwrap();
    assert_root_setup_passes(&client, &fixed).await;
    daemon.shutdown().await;

    let daemon = Daemon::start(config).await.unwrap();
    let client = Client::connect(daemon.socket(), "cutover").await.unwrap();
    assert_eq!(client.status().await.unwrap().places.root, fixed);
    assert!(client.claim_cutover_review().await.unwrap().is_none());
    assert_eq!(
        fs::read(fixed.join("concierge/keep.txt")).unwrap(),
        b"Concierge data\n"
    );
    assert_root_setup_passes(&client, &fixed).await;
    daemon.shutdown().await;
}
