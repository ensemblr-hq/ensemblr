#![cfg(target_os = "linux")]
#![expect(
    clippy::unwrap_used,
    reason = "a broken synthetic cutover fixture should fail at the exact assertion"
)]

#[path = "support/cutover/mod.rs"]
mod support;

use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::os::unix::fs::symlink;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use ensemblr_core::HarnessId;
use ensemblr_core::cutover::{CutoverPathProblem, CutoverSkipReason, CutoverVerdict};
use ensemblr_core::paths::Places;
use ensemblr_core::product::{Channel, Product, UpdatePolicy};
use ensemblr_daemon::{Config, testing::InProcess};
use ensemblr_protocol::{
    CutoverApplyProblem, CutoverFailure, CutoverRequest, CutoverResource, CutoverResponse,
    CutoverScanProblem, Failure, Request, Response,
};
use support::legacy_root::{ConfigCase, LegacyRoot};
use support::manifest::Manifest;
use tokio::time::{sleep, timeout};

fn config(fixture: &LegacyRoot, update_policy: UpdatePolicy) -> Config {
    let places = Places {
        root: fixture.places.root.clone(),
        config_dir: fixture.places.config_dir.clone(),
        data_dir: fixture.places.data_dir.clone(),
        socket: fixture.places.runtime_dir.join("daemon.sock"),
    };
    let mut config = Config::new(places);
    config.product = Product {
        channel: Channel::Release,
        update_policy,
    };
    config.harnesses = false;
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

async fn dry_run(daemon: &InProcess) -> ensemblr_core::cutover::CutoverPlan {
    match daemon
        .request(Request::Cutover(CutoverRequest::DryRun))
        .await
        .unwrap()
    {
        Response::Cutover(CutoverResponse::Plan { plan }) => plan,
        answer => panic!("cutover dry run answered {answer:?}"),
    }
}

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

#[tokio::test]
async fn cutover_is_for_release_builds_only() {
    let fixture = LegacyRoot::build(ConfigCase::Valid).unwrap();
    let developer = InProcess::open(config(&fixture, UpdatePolicy::Developer)).unwrap();
    assert_eq!(
        developer
            .request(Request::Cutover(CutoverRequest::DryRun))
            .await,
        Err(Failure::Cutover(CutoverFailure::WrongChannel {
            channel: Channel::Release,
        }))
    );
    developer.close();
}

#[tokio::test]
async fn cutover_refuses_malformed_or_running_legacy() {
    let malformed_fixture = LegacyRoot::build(ConfigCase::Malformed).unwrap();
    let malformed =
        InProcess::open(config(&malformed_fixture, UpdatePolicy::SelfUpdating)).unwrap();
    assert_eq!(
        malformed
            .request(Request::Cutover(CutoverRequest::DryRun))
            .await,
        Err(Failure::Cutover(CutoverFailure::Scan {
            detail: CutoverScanProblem::ConfigParse,
        }))
    );
    malformed.close();

    let running_fixture = LegacyRoot::build(ConfigCase::Valid).unwrap();
    let legacy = running_fixture.spawn_legacy_process().unwrap();
    assert_ne!(legacy.id(), 0);
    fs::remove_file(&running_fixture.singleton_lock).unwrap();
    let running = InProcess::open(config(&running_fixture, UpdatePolicy::SelfUpdating)).unwrap();
    assert_eq!(
        running
            .request(Request::Cutover(CutoverRequest::DryRun))
            .await,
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
        symlinked
            .request(Request::Cutover(CutoverRequest::DryRun))
            .await,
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
        oversized
            .request(Request::Cutover(CutoverRequest::DryRun))
            .await,
        Err(Failure::Cutover(CutoverFailure::Scan {
            detail: CutoverScanProblem::ResourceLimit {
                resource: CutoverResource::ConfigBytes,
            },
        }))
    );
    oversized.close();
}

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
    hanging_config
        .git_env
        .push(("HOSTILE_GIT_PID".into(), hanging_pid.as_os_str().to_owned()));
    let hanging = InProcess::open(hanging_config).unwrap();
    let started = Instant::now();
    assert_eq!(
        hanging
            .request(Request::Cutover(CutoverRequest::DryRun))
            .await,
        Err(Failure::Cutover(CutoverFailure::Scan {
            detail: CutoverScanProblem::GitTimeout,
        }))
    );
    assert!(started.elapsed() < Duration::from_secs(10));
    let pid = fs::read_to_string(&hanging_pid).unwrap();
    assert!(!PathBuf::from("/proc").join(pid.trim()).exists());
    hanging.close();

    let oversized_fixture = LegacyRoot::build(ConfigCase::Valid).unwrap();
    let oversized_command = oversized_fixture.top().join("hostile-git-output");
    write_executable(&oversized_command, "#!/bin/sh\nhead -c 131072 /dev/zero\n");
    let mut oversized_config = config(&oversized_fixture, UpdatePolicy::SelfUpdating);
    oversized_config.git = oversized_command;
    let oversized = InProcess::open(oversized_config).unwrap();
    assert_eq!(
        oversized
            .request(Request::Cutover(CutoverRequest::DryRun))
            .await,
        Err(Failure::Cutover(CutoverFailure::Scan {
            detail: CutoverScanProblem::ResourceLimit {
                resource: CutoverResource::GitOutputBytes,
            },
        }))
    );
    oversized.close();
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

#[tokio::test]
async fn apply_checks_the_exact_rescan_and_a_repeat_is_idempotent() {
    let fixture = LegacyRoot::build(ConfigCase::Valid).unwrap();
    let daemon = InProcess::open(config(&fixture, UpdatePolicy::SelfUpdating)).unwrap();
    let reviewed = dry_run(&daemon).await;
    fs::write(
        &fixture.config,
        b"{\"schemaVersion\":1,\"app\":{\"general\":{\"language\":\"fr\"}}}\n",
    )
    .unwrap();
    let before_refusal = fixture.manifest().unwrap();

    let stale = daemon
        .request(Request::Cutover(CutoverRequest::Apply {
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
        .request(Request::Cutover(CutoverRequest::Apply {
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
    let allowed = vec![
        fixture
            .places
            .data_dir
            .strip_prefix(fixture.top())
            .unwrap()
            .to_owned(),
    ];
    assert_eq!(
        before_apply.changes_outside(&fixture.manifest().unwrap(), &allowed),
        Vec::<PathBuf>::new()
    );

    let repeat = dry_run(&daemon).await;
    let repeated = daemon
        .request(Request::Cutover(CutoverRequest::Apply {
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

#[tokio::test]
async fn simultaneous_apply_requests_are_serialized_around_the_rescan_and_writes() {
    let fixture = LegacyRoot::build(ConfigCase::Valid).unwrap();
    let daemon = InProcess::open(config(&fixture, UpdatePolicy::SelfUpdating)).unwrap();
    let plan = dry_run(&daemon).await;
    let request = Request::Cutover(CutoverRequest::Apply {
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
            .request(Request::Cutover(CutoverRequest::Apply {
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

#[tokio::test]
async fn apply_revalidates_a_path_swap_after_the_fingerprint_rescan() {
    let fixture = LegacyRoot::build(ConfigCase::Valid).unwrap();
    let barrier = tempfile::tempdir().unwrap();
    let counter = barrier.path().join("count");
    let armed = barrier.path().join("armed");
    let block_at = barrier.path().join("block-at");
    let ready = barrier.path().join("ready");
    let release = barrier.path().join("release");
    let git = barrier.path().join("git-barrier");
    fs::write(
        &git,
        r#"#!/bin/sh
set -eu
count=0
if [ -f "$CUTOVER_GIT_COUNT" ]; then count=$(cat "$CUTOVER_GIT_COUNT"); fi
count=$((count + 1))
printf '%s\n' "$count" > "$CUTOVER_GIT_COUNT"
if [ -f "$CUTOVER_GIT_ARMED" ] && [ "$count" -eq "$(cat "$CUTOVER_GIT_BLOCK_AT")" ]; then
  : > "$CUTOVER_GIT_READY"
  while [ ! -f "$CUTOVER_GIT_RELEASE" ]; do sleep 0.01; done
fi
exec git "$@"
"#,
    )
    .unwrap();
    fs::set_permissions(&git, fs::Permissions::from_mode(0o755)).unwrap();
    fs::write(&counter, "0\n").unwrap();
    let mut daemon_config = config(&fixture, UpdatePolicy::SelfUpdating);
    daemon_config.git = git;
    daemon_config.git_env.extend([
        ("CUTOVER_GIT_COUNT".into(), counter.as_os_str().to_owned()),
        ("CUTOVER_GIT_ARMED".into(), armed.as_os_str().to_owned()),
        (
            "CUTOVER_GIT_BLOCK_AT".into(),
            block_at.as_os_str().to_owned(),
        ),
        ("CUTOVER_GIT_READY".into(), ready.as_os_str().to_owned()),
        ("CUTOVER_GIT_RELEASE".into(), release.as_os_str().to_owned()),
    ]);
    let daemon = InProcess::open(daemon_config).unwrap();
    let plan = dry_run(&daemon).await;
    let scan_calls = fs::read_to_string(&counter)
        .unwrap()
        .trim()
        .parse::<u64>()
        .unwrap();
    fs::write(&counter, "0\n").unwrap();
    fs::write(&block_at, format!("{}\n", scan_calls.saturating_add(1))).unwrap();
    fs::write(&armed, b"\n").unwrap();
    let request = Request::Cutover(CutoverRequest::Apply {
        fingerprint: plan.fingerprint,
    });
    let source = PathBuf::from(plan.facts.projects[0].source.as_str());
    let replacement = PathBuf::from(plan.facts.projects[1].source.as_str());
    let moved = fixture.top().join("moved-during-revalidation");

    let swapping = async {
        timeout(Duration::from_secs(20), async {
            while !ready.exists() {
                sleep(Duration::from_millis(10)).await;
            }
        })
        .await
        .unwrap();
        fs::rename(&source, &moved).unwrap();
        symlink(&replacement, &source).unwrap();
        let data_before = Manifest::capture(
            &fixture.places.data_dir,
            &[],
            &[],
            fixture.command_environment(),
        )
        .unwrap();
        fs::write(&release, b"\n").unwrap();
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
    daemon.close();
}

fn write_executable(path: &std::path::Path, script: &str) {
    fs::write(path, script).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}
