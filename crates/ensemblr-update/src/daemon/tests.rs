//! Worker tests with disk fixtures and an injected startup installer. No server, service or swap.

use std::cell::Cell;
use std::fs;
use std::os::unix::fs::PermissionsExt;

use ensemblr_base::build::PackageManager;

use super::*;
use crate::{Arch, Config, Platform, Progress, Target, layout::Layout};

const CURRENT: &str = "0.2.6";
const CANDIDATE: &str = "0.3.0";

/// Creates a self-updating worker with an isolated Linux staging layout on either host.
fn fixture(enabled: bool) -> (tempfile::TempDir, Arc<Updates>, Staged) {
    let folder = tempfile::tempdir().unwrap();
    let image = folder.path().join("Ensemblr.AppImage");
    fs::write(&image, "old").unwrap();
    let staging = folder.path().join("updates");
    let target = Target::new(Platform::Linux, Arch::X64).unwrap();
    let key = include_str!("../../tests/fixtures/minisign/good.pub")
        .lines()
        .last()
        .unwrap();
    let config = Config::new(App::Ensemblr, CURRENT, target, &image, &staging).with_public_key(key);
    let layout = Layout::new(&staging, &image).unwrap();
    let ready = layout.ready_dir();
    fs::create_dir_all(&ready).unwrap();
    let path = ready.join(App::Ensemblr.artifact_name(CANDIDATE, target));
    fs::write(
        &path,
        include_bytes!("../../tests/fixtures/minisign/payload.bin"),
    )
    .unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
    fs::write(
        path.with_added_extension("minisig"),
        include_str!("../../tests/fixtures/minisign/ensemblr-0.3.0.minisig"),
    )
    .unwrap();
    let staged = Staged {
        version: CANDIDATE.into(),
        path,
    };
    fs::write(layout.staged_file(), serde_json::to_vec(&staged).unwrap()).unwrap();
    let worker = Updates::with_installation(
        Some(launch::Installation::new(config)),
        enabled,
        UpdatePolicy::SelfUpdating,
    );
    (folder, worker, staged)
}

#[tokio::test]
async fn developer_and_managed_builds_start_no_worker_or_install() {
    for policy in [
        UpdatePolicy::Developer,
        UpdatePolicy::ManagedExternally(PackageManager::Nix),
        UpdatePolicy::ManagedExternally(PackageManager::Homebrew),
    ] {
        let worker = Updates::with_policy(App::Ensemblr, CURRENT, true, policy);
        let (_stopping, receiver) = watch::channel(false);
        assert!(worker.spawn(receiver).is_none());
        assert!(worker.prepare_start(|| true).unwrap().is_none());
        assert_eq!(worker.snapshot().state, UpdateState::Unsupported);
        assert_eq!(
            worker
                .install(
                    CANDIDATE.into(),
                    false,
                    || -> Result<fn(bool), _> { panic!("the install must not reach admission") },
                    async {}
                )
                .await,
            UpdateRestart::Unavailable,
        );
    }
}

#[test]
fn disabling_cancels_download_and_invalidates_an_old_completion() {
    let (_folder, worker, _) = fixture(true);
    let generation = worker.enabled_generation().unwrap();
    let step = Step::Downloading(Progress {
        received: 4,
        total: Some(8),
    });
    assert!(worker.download_step(generation, step));
    assert_eq!(
        worker.snapshot().state,
        UpdateState::Downloading {
            progress: UpdateProgress {
                downloaded: 4,
                total: Some(8)
            }
        }
    );
    worker.set_enabled(false);
    assert!(!worker.download_step(generation, step));
    assert_eq!(worker.snapshot().state, UpdateState::Idle);
    worker.set_enabled(true);
    assert!(!worker.publish(
        generation,
        UpdateState::Ready {
            version: CANDIDATE.into()
        }
    ));
    let generation = worker.enabled_generation().unwrap();
    assert!(worker.download_step(generation, step));
}

#[tokio::test]
async fn busy_refusal_does_not_defer_and_an_idle_quit_installs_only_at_startup() {
    let (_folder, worker, staged) = fixture(true);
    worker.set_state(UpdateState::Ready {
        version: CANDIDATE.into(),
    });
    let busy = worker
        .install(
            CANDIDATE.into(),
            false,
            || -> Result<fn(bool), _> { Err(UpdateRestart::TurnsRunning { count: 2 }) },
            async {},
        )
        .await;
    assert_eq!(busy, UpdateRestart::TurnsRunning { count: 2 });
    let installation = worker.installation.as_ref().unwrap();
    assert_eq!(
        installation.updater().unwrap().deferred_install().unwrap(),
        None
    );

    let deferred = worker
        .install(
            CANDIDATE.into(),
            true,
            || -> Result<fn(bool), _> { panic!("deferral must not check turn admission") },
            async {},
        )
        .await;
    assert_eq!(deferred, UpdateRestart::Accepted);
    let called = Cell::new(false);
    worker.set_enabled(false);
    let ignored = worker
        .prepare(installation, |_, _| {
            called.set(true);
            Ok(())
        })
        .unwrap();
    assert!(ignored.is_none());
    assert!(!called.get());

    worker.set_enabled(true);
    let restart = worker
        .prepare(installation, |_, candidate| {
            assert_eq!(candidate, &staged);
            called.set(true);
            Ok(())
        })
        .unwrap();
    assert!(restart.is_some());
    assert!(called.get());
}

#[test]
fn a_restart_hint_requires_the_exact_locally_ready_version_once() {
    let (_folder, worker, _) = fixture(true);
    worker.set_state(UpdateState::Ready {
        version: CANDIDATE.into(),
    });

    assert_eq!(worker.receive_restart_hint("0.3.2".into()), None);
    assert_eq!(
        worker.receive_restart_hint(CANDIDATE.into()).as_deref(),
        Some(CANDIDATE)
    );
    assert_eq!(worker.receive_restart_hint(CANDIDATE.into()), None);

    worker.set_enabled(false);
    worker.set_state(UpdateState::Ready {
        version: "0.3.3".into(),
    });
    assert_eq!(worker.receive_restart_hint("0.3.3".into()), None);
}

#[tokio::test]
async fn deferred_version_survives_a_check_for_a_newer_release() {
    let (_folder, worker, staged) = fixture(true);
    let installation = worker.installation.as_ref().unwrap();
    installation
        .updater()
        .unwrap()
        .defer_install(&staged)
        .unwrap();
    let generation = worker.enabled_generation().unwrap();
    assert_eq!(worker.check(generation, None), None);
    assert_eq!(
        worker.snapshot().state,
        UpdateState::Ready {
            version: CANDIDATE.into()
        }
    );
    assert_eq!(
        installation.updater().unwrap().deferred_install().unwrap(),
        Some(staged)
    );
}

#[tokio::test]
async fn a_hint_for_a_version_absent_from_the_feed_does_not_stage_an_update() {
    use crate::test_support::{Reply, Stub};

    let server = Stub::start();
    server.route(
        "/repos/o/r/releases?per_page=30",
        Reply::ok(r#"[{"tag_name":"v0.2.6","draft":false,"prerelease":false,"assets":[]}]"#),
    );
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("Ensemblr.AppImage");
    fs::write(&path, "old").unwrap();
    let config = Config::new(
        App::Ensemblr,
        CURRENT,
        Target::new(Platform::Linux, Arch::X64).unwrap(),
        &path,
        &folder.path().join("staging"),
    )
    .with_source(crate::Source::custom(&server.base, &server.base, "o/r"));
    let worker = Updates::with_installation(
        Some(launch::Installation::new(config)),
        true,
        UpdatePolicy::SelfUpdating,
    );
    let (stop, stopping) = watch::channel(false);
    let task = worker.spawn(stopping).unwrap();

    let mut states = worker.subscribe();
    worker.receive_available_hint("999.0.0".into());
    tokio::time::timeout(Duration::from_secs(1), states.changed())
        .await
        .unwrap()
        .unwrap();
    tokio::time::timeout(
        Duration::from_secs(1),
        states.wait_for(|s| s.state == UpdateState::Idle),
    )
    .await
    .unwrap()
    .unwrap();
    worker.receive_available_hint("999.0.0".into());
    assert!(worker.available_hint().is_none());
    assert!(worker.receive_restart_hint("999.0.0".into()).is_none());
    stop.send_replace(true);
    task.await.unwrap();
}

#[test]
fn a_watchdog_failure_leaves_the_verified_stage_ready_with_the_error() {
    let (_folder, worker, staged) = fixture(true);
    let version = staged.version;
    worker.set_state(UpdateState::Installing);
    worker.install_failed(
        worker.installation.as_ref().unwrap(),
        worker.enabled_generation().unwrap(),
        version.clone(),
        &crate::UpdateError::WatchdogNotReady,
    );
    assert_eq!(worker.snapshot().state, UpdateState::Ready { version });
    assert_eq!(
        worker.snapshot().last_install_error.as_deref(),
        Some(INSTALL_ERROR)
    );
}

#[tokio::test]
async fn stopping_cancels_a_restart_waiting_behind_a_blocked_check() {
    let (_folder, worker, _) = fixture(true);
    let generation = worker.enabled_generation().unwrap();
    let _checking = worker.operation.lock().await;
    let request = worker.install(
        CANDIDATE.into(),
        false,
        || -> Result<fn(bool), _> { panic!("a stopped worker must not reserve admission") },
        async { panic!("a stopped worker must not publish a hint") },
    );
    tokio::pin!(request);
    assert!(
        tokio::time::timeout(Duration::from_millis(10), &mut request)
            .await
            .is_err()
    );

    assert!(worker.stop_and_relaunch().await.is_none());
    assert_eq!(request.await, UpdateRestart::Unavailable);
    assert!(!worker.publish(generation, UpdateState::Checking));
}
