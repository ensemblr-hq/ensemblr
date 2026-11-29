//! Worker tests with disk fixtures and an injected startup installer. No server, service or swap.

use std::cell::Cell;
use std::fs;

use ensemblr_base::build::PackageManager;

use super::*;
use crate::{Arch, Config, Platform, Progress, Target, layout::Layout};

const CURRENT: &str = "0.3.0";
const CANDIDATE: &str = "0.3.1";

/// Creates a self-updating worker with an isolated Linux staging layout on either host.
fn fixture(enabled: bool) -> (tempfile::TempDir, Arc<Updates>, Staged) {
    let folder = tempfile::tempdir().unwrap();
    let image = folder.path().join("Ensemblr.AppImage");
    fs::write(&image, "old").unwrap();
    let staging = folder.path().join("updates");
    let target = Target::new(Platform::Linux, Arch::X64).unwrap();
    let config = Config::new(App::Ensemblr, CURRENT, target, &image, &staging);
    let layout = Layout::new(&staging, &image).unwrap();
    let ready = layout.ready_dir();
    fs::create_dir_all(&ready).unwrap();
    let path = ready.join(App::Ensemblr.artifact_name(CANDIDATE, target));
    fs::write(&path, "candidate").unwrap();
    let staged = Staged {
        version: CANDIDATE.into(),
        path,
    };
    fs::write(layout.staged_file(), serde_json::to_vec(&staged).unwrap()).unwrap();
    let worker = Updates::with_installation(
        Some(launch::Installation { config }),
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
        assert!(worker.prepare_start().is_none());
        assert_eq!(worker.snapshot().state, UpdateState::Unsupported);
        assert_eq!(
            worker
                .install(CANDIDATE.into(), false, None, || -> Result<fn(bool), _> {
                    panic!("the install must not reach admission")
                })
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
        .install(CANDIDATE.into(), false, None, || -> Result<fn(bool), _> {
            Err(UpdateRestart::TurnsRunning { count: 2 })
        })
        .await;
    assert_eq!(busy, UpdateRestart::TurnsRunning { count: 2 });
    let installation = worker.installation.as_ref().unwrap();
    assert_eq!(
        installation.updater().unwrap().deferred_install().unwrap(),
        None
    );

    let deferred = worker
        .install(CANDIDATE.into(), true, None, || {
            Ok(|installed: bool| {
                assert!(!installed, "quit must not swap the current installation");
            })
        })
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
