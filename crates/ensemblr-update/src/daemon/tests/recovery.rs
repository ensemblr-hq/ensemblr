//! Live update requests and failure recovery with private installation fixtures.

use super::*;
use crate::Updater;
use crate::install::Installed;
use crate::marker::Reopen;

/// Builds a worker that owns a staged fixture and can self-check its original.
fn owned_fixture() -> (tempfile::TempDir, Arc<Updates>, Staged) {
    let (folder, mut worker, staged) = fixture(true);
    let slot = &mut Arc::get_mut(&mut worker).unwrap().installation;
    *slot = Some(
        slot.take()
            .unwrap()
            .with_instance(folder.path(), &folder.path().join("socket")),
    );
    let installation = worker.installation.as_ref().unwrap();
    let path = &installation.config.install_path;
    fs::write(
        path,
        format!("#!/bin/sh\nprintf '%s' '{{\"schema\":1,\"version\":\"{CURRENT}\"}}'\n"),
    )
    .unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o700)).unwrap();
    (folder, worker, staged)
}

/// Arms a format-changing marker and puts the original at the install path.
fn unfinished_forward() -> (tempfile::TempDir, Arc<Updates>, Staged, Installed) {
    let (folder, worker, staged) = owned_fixture();
    let installation = worker.installation.as_ref().unwrap();
    let updater = installation.updater().unwrap();
    let installed = arm_fixture(&updater, installation, &staged, false.into());
    installed
        .exchange(&installed.layout.lock().unwrap())
        .unwrap();
    worker.set_state(UpdateState::Ready {
        version: staged.version.clone(),
    });
    (folder, worker, staged, installed)
}

/// Uses `updater` to exchange the signed `staged` fixture and returns the
/// installed transaction for `installation` with the supplied `reopen` choice.
fn arm_fixture(
    updater: &Updater,
    installation: &launch::Installation,
    staged: &Staged,
    reopen: Reopen,
) -> Installed {
    updater
        .install_for(
            staged,
            installation.owner.clone().unwrap(),
            reopen,
            |path| Ok(copy_report(staged, path)),
            || true,
        )
        .unwrap()
}

/// Returns the format-changing fixture report for the staged or installed `path`.
fn copy_report(staged: &Staged, path: &Path) -> crate::inspect::CopyReport {
    let version = if path == staged.path {
        CANDIDATE
    } else {
        CURRENT
    };
    crate::inspect::CopyReport {
        version: version.parse().unwrap(),
        formats: None,
    }
}

/// Both marker-writing paths carry the requesting identity to the post-confirmation launch.
#[test]
fn desktop_identity_reaches_the_reopen_step_from_both_marker_writers() {
    let desktop = DesktopProcess::capture(i32::try_from(std::process::id()).unwrap()).unwrap();
    let reopen = Reopen {
        requested: true,
        desktop: Some(desktop),
    };
    for resumed in [false, true] {
        let (folder, old, staged) = owned_fixture();
        let installation = old.installation.as_ref().unwrap();
        let updater = installation.updater().unwrap();
        let marker_reopen = if resumed { false.into() } else { reopen };
        let installed = arm_fixture(&updater, installation, &staged, marker_reopen);
        if resumed {
            installed
                .exchange(&installed.layout.lock().unwrap())
                .unwrap();
            updater
                .finish_install(
                    &installed,
                    Some(reopen),
                    |path| Ok(copy_report(&staged, path)),
                    || true,
                )
                .unwrap();
        }
        let candidate = Updates::with_installation(
            Some(
                launch::Installation::new(
                    Config {
                        current_version: CANDIDATE.into(),
                        ..installation.config.clone()
                    },
                    false,
                )
                .with_instance(folder.path(), &folder.path().join("socket")),
            ),
            true,
            UpdatePolicy::SelfUpdating,
        );
        assert!(candidate.prepare_start(|| true).unwrap().is_none());
        let reopened = Cell::new(None);
        candidate.confirm_started_with(false, |_, identity| {
            assert!(!installed.layout.marker().exists());
            reopened.set(identity);
        });
        assert_eq!(reopened.get(), Some(desktop), "resumed={resumed}");
    }
}

/// A descriptor shortage keeps the same offer retryable. A later swap still verifies it.
#[tokio::test]
async fn a_local_reverification_failure_keeps_the_offer_retryable() {
    use rustix::process::{Resource, Rlimit, getrlimit, setrlimit};

    let (_folder, worker, staged) = owned_fixture();
    let installation = worker.installation.as_ref().unwrap();
    let updater = installation.updater().unwrap();
    let generation = worker.enabled_generation().unwrap();
    worker.set_state(UpdateState::Installing);
    let resource = Resource::Nofile;
    let original = getrlimit(resource);
    setrlimit(
        resource,
        Rlimit {
            current: Some(0),
            ..original
        },
    )
    .unwrap();
    worker.install_failed(
        installation,
        generation,
        CANDIDATE.into(),
        &crate::UpdateError::Io(rustix::io::Errno::MFILE.into()),
    );
    setrlimit(resource, original).unwrap();
    assert_eq!(
        worker.snapshot().state,
        UpdateState::Ready {
            version: CANDIDATE.into()
        }
    );
    assert_eq!(
        worker.snapshot().last_install_error.as_deref(),
        Some(INSTALL_ERROR)
    );
    fs::write(&staged.path, "modified fixture").unwrap();
    let answer = worker
        .install(
            staged.version,
            InstallAction::Restart {
                approved: 0,
                desktop: None,
            },
            |_| Ok(|_| {}),
            async {},
        )
        .await;
    assert!(matches!(answer, UpdateRestart::Failed { .. }), "{answer:?}");
    assert!(matches!(
        worker.snapshot().state,
        UpdateState::Failed { .. }
    ));
    assert!(updater.was_rolled_back(CANDIDATE).unwrap());
    assert!(!updater.layout.marker().exists());
}

/// A live Restart retires a missing candidate and wakes the check worker.
#[tokio::test]
async fn retiring_a_missing_forward_update_wakes_the_worker() {
    let (_folder, worker, staged, installed) = unfinished_forward();
    fs::remove_file(&staged.path).unwrap();
    let answer = worker
        .install(
            staged.version,
            InstallAction::Restart {
                approved: 0,
                desktop: None,
            },
            |_| Ok(|_| {}),
            async {},
        )
        .await;
    assert!(matches!(answer, UpdateRestart::Failed { .. }), "{answer:?}");
    assert!(!installed.layout.marker().exists());
    assert!(matches!(
        worker.snapshot().state,
        UpdateState::Failed { .. }
    ));
    tokio::time::timeout(Duration::from_millis(100), worker.changed.notified())
        .await
        .expect("retirement should wake a new check");
}

/// An exchange that fails its verification leaves an unknown copy installed,
/// so the daemon about to stop keeps its admission closed.
#[test]
fn an_unsettled_exchange_stops_the_daemon_and_admits_nothing() {
    let (_folder, worker, staged) = fixture(true);
    worker.set_state(UpdateState::Installing);
    worker.swap.send_replace(Swap::Committing);
    let generation = worker.enabled_generation().unwrap();
    let kept = Cell::new(None);
    let exchanged =
        || crate::UpdateError::AfterExchange(Box::new(crate::UpdateError::InstallSuperseded));
    let failed = Err(exchanged());
    let error = exchanged();

    worker.settle_swap(Some(|keep| kept.set(Some(keep))), &failed);
    worker.install_failed(
        worker.installation.as_ref().unwrap(),
        generation,
        staged.version,
        &error,
    );

    assert_eq!(*worker.swap.borrow(), Swap::Unsettled);
    assert_eq!(kept.get(), Some(true), "turns were let in again");
    assert!(worker.admit_prompt().is_none());
    assert!(!worker.before_turn(|| panic!("a turn started")));
}
