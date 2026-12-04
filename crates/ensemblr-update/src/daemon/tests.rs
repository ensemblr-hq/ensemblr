//! Worker tests with disk fixtures and an injected startup installer. No server, service or swap.

mod manual;
mod recovery;

use std::fs;
use std::os::unix::fs::PermissionsExt;

use crate::Step;
use ensemblr_base::build::PackageManager;
use ensemblr_base::update::UpdateProgress;

use super::*;

/// An install can close the gate to new prompts while an admitted prompt reserves its turn.
#[test]
fn an_existing_admission_can_start_its_turn_while_install_waits() {
    let (_folder, worker, _) = fixture(true);
    let admitted = worker.admit_prompt().unwrap();
    worker.set_installing_for_test(true);
    assert!(worker.admit_prompt().is_none());
    assert!(admitted.before_turn(|| {}));
    worker.stop();
    assert!(!admitted.before_turn(|| panic!("stopped")));
}
use crate::{Arch, Config, Platform, Progress, Staged, Target, layout::Layout};

const CURRENT: &str = "0.2.6";
const CANDIDATE: &str = "0.3.0";

/// Idle publication follows reservation release so a waiting actor can wake once.
#[test]
fn a_rejected_admission_releases_before_ready_is_published() {
    struct Admission<'a>(&'a Updates);
    impl Drop for Admission<'_> {
        fn drop(&mut self) {
            assert_eq!(self.0.snapshot().state, UpdateState::Installing);
        }
    }
    let (_folder, worker, _) = fixture(true);
    let ready = UpdateState::Ready {
        version: CANDIDATE.into(),
    };
    worker.set_state(ready.clone());
    let mut desktop = None;
    let (_, admitted) = worker
        .reserve(CANDIDATE, InstallAction::Hint, |_| {
            desktop = worker.register_client(App::Ensemblr, "ensemblr-app 0.3.0", true);
            Ok(Admission(&worker))
        })
        .unwrap();
    assert!(admitted.is_none());
    assert_eq!(worker.snapshot().state, ready);
    assert!(desktop.is_some());
}

/// A desktop connecting in candidate inspection defers the verified swap.
#[test]
fn a_desktop_connecting_during_self_check_defers_a_hint() {
    let (folder, worker, staged) = fixture(true);
    let updater = worker.installation.as_ref().unwrap().updater().unwrap();
    let generation = worker.enabled_generation().unwrap();
    worker.set_state(UpdateState::Installing);
    let desktop = std::cell::RefCell::new(None);
    let owner = crate::marker::Owner {
        uid: rustix::process::geteuid().as_raw(),
        data: folder.path().to_owned(),
        socket: folder.path().join("socket"),
    };
    let result = worker
        .commit_or_defer(
            generation,
            InstallAction::Hint,
            |permit| {
                updater.install_for(
                    &staged,
                    owner,
                    false,
                    |path| {
                        let version = if path == staged.path {
                            desktop.replace(worker.register_client(
                                App::Ensemblr,
                                "ensemblr-app 0.3.0",
                                true,
                            ));
                            CANDIDATE
                        } else {
                            CURRENT
                        };
                        Ok(crate::inspect::CopyReport {
                            version: semver::Version::parse(version).unwrap(),
                            formats: None,
                        })
                    },
                    permit,
                )
            },
            || updater.defer_install(&staged),
        )
        .unwrap();
    assert!(desktop.borrow().is_some());
    assert!(result.is_none());
    assert_eq!(updater.deferred_install().unwrap(), Some(staged));
    assert_eq!(
        fs::read_to_string(updater.layout.install_path()).unwrap(),
        "old"
    );
    assert!(!updater.layout.marker().exists());
}

/// Only a local desktop makes an otherwise idle peer defer.
#[test]
fn a_hint_treats_only_a_local_desktop_as_busy() {
    for (client, local, deferred) in [
        (None, true, false),
        (Some("ensemblr 0.3.0"), true, false),
        (Some("ensemblr-app 0.3.0"), false, false),
        (Some("ensemblr-app 0.3.0"), true, true),
    ] {
        let (_folder, worker, _) = fixture(true);
        worker.set_state(UpdateState::Ready {
            version: CANDIDATE.into(),
        });
        let _desktop = client.and_then(|name| worker.register_client(App::Ensemblr, name, local));
        let (_, live) = worker
            .reserve(CANDIDATE, InstallAction::Hint, |approved| {
                assert_eq!(approved, 0);
                Ok(())
            })
            .unwrap();
        assert_eq!(live.is_none(), deferred, "{client:?} {local}");
    }
}

/// A desktop arriving while local admission is checked still defers the hint.
#[tokio::test]
async fn a_desktop_arriving_before_reservation_defers_the_hint_once() {
    let (_folder, worker, staged) = fixture(true);
    let ready = UpdateState::Ready {
        version: CANDIDATE.into(),
    };
    worker.set_state(ready.clone());
    let join = Arc::clone(&worker);
    assert_eq!(
        worker.receive_restart_hint(CANDIDATE.into()).as_deref(),
        Some(CANDIDATE)
    );
    let answer = worker
        .install(
            CANDIDATE.into(),
            InstallAction::Hint,
            move |_| {
                let desktop = join
                    .register_client(App::Ensemblr, "ensemblr-app 0.3.0", true)
                    .unwrap();
                Ok(move |_| drop(desktop))
            },
            async { panic!("a received hint must not be sent or swapped") },
        )
        .await;
    assert_eq!(answer, UpdateRestart::Accepted);
    assert_eq!(worker.receive_restart_hint(CANDIDATE.into()), None);
    assert_eq!(worker.snapshot().state, ready);
    let updater = worker.installation.as_ref().unwrap().updater().unwrap();
    assert_eq!(updater.deferred_install().unwrap(), Some(staged));
    assert_eq!(
        fs::read_to_string(updater.layout.install_path()).unwrap(),
        "old"
    );
}

/// Restart checks the current count against the approval after checking the version.
#[test]
fn restart_approval_uses_the_count_at_reservation() {
    for (approved, count, eligible) in [(1, 2, false), (2, 1, true), (0, 1, false), (0, 0, true)] {
        let (_folder, worker, _) = fixture(true);
        worker.state.send_modify(|snapshot| {
            snapshot.state = UpdateState::Ready {
                version: CANDIDATE.into(),
            };
            snapshot.last_install_error = Some("previous failure".into());
        });
        let old = worker.snapshot();
        let restart = InstallAction::Restart {
            approved,
            desktop: None,
        };
        assert!(matches!(
            worker.reserve::<fn(bool)>(CURRENT, restart, |_| panic!("stale")),
            Err(UpdateRestart::Stale)
        ));
        assert_eq!(worker.snapshot(), old);
        let result = worker.reserve(CANDIDATE, restart, |limit| {
            check_approval(limit, count)?;
            Ok(())
        });
        if eligible {
            assert!(matches!(result, Ok((_, Some(())))));
        } else {
            assert!(
                matches!(result, Err(UpdateRestart::TurnsRunning { count: actual }) if actual == count)
            );
            assert_eq!(worker.snapshot(), old);
        }
    }
}

/// A local admission wait must let either runtime worker stop or disable the updater.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_stop_or_preference_change_can_run_during_local_admission() {
    for stop in [false, true] {
        let (_folder, worker, _) = fixture(true);
        worker.set_state(UpdateState::Ready {
            version: CANDIDATE.into(),
        });
        let (entered, waiting) = tokio::sync::oneshot::channel();
        let (resume, release) = std::sync::mpsc::channel();
        let install = Arc::clone(&worker);
        let result = tokio::task::spawn_blocking(move || {
            install.reserve(
                CANDIDATE,
                InstallAction::Restart {
                    approved: 0,
                    desktop: None,
                },
                |_| {
                    entered.send(()).unwrap();
                    release.recv_timeout(Duration::from_secs(2)).unwrap();
                    Ok(())
                },
            )
        });
        waiting.await.unwrap();
        if stop {
            worker.stop();
        } else {
            worker.set_enabled(false);
        }
        resume.send(()).unwrap();
        assert!(matches!(
            result.await.unwrap(),
            Err(UpdateRestart::Unavailable)
        ));
    }
}

#[tokio::test]
async fn an_install_waits_for_in_flight_prompt_admission() {
    let (_folder, worker, _) = fixture(true);
    worker.set_state(UpdateState::Ready {
        version: CANDIDATE.into(),
    });
    let prompt = worker.admit_prompt().unwrap();
    let release = Arc::clone(&worker);
    let waiting = tokio::task::spawn_blocking(move || {
        release.reserve(
            CANDIDATE,
            InstallAction::Restart {
                approved: 0,
                desktop: None,
            },
            |_| Ok(()),
        )
    });
    let mut state = worker.subscribe();
    state
        .wait_for(|state| state.state == UpdateState::Installing)
        .await
        .unwrap();
    assert!(!waiting.is_finished());
    assert!(worker.admit_prompt().is_none());
    drop(prompt);
    assert!(waiting.await.unwrap().is_ok());
}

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
    layout
        .private(true)
        .unwrap()
        .child(Path::new("ready"), true)
        .unwrap();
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
        Some(launch::Installation::new(config, false)),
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
                    InstallAction::Restart {
                        approved: 0,
                        desktop: None
                    },
                    |_| -> Result<fn(bool), _> { panic!("the install must not reach admission") },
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
            InstallAction::Restart {
                approved: 0,
                desktop: None,
            },
            |_| -> Result<fn(bool), _> { Err(UpdateRestart::TurnsRunning { count: 2 }) },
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
            InstallAction::Defer,
            |_| -> Result<fn(bool), _> { panic!("deferral must not check turn admission") },
            async {},
        )
        .await;
    assert_eq!(deferred, UpdateRestart::Accepted);
    assert_eq!(
        installation.updater().unwrap().deferred_install().unwrap(),
        Some(staged)
    );
    worker.set_enabled(false);
    assert!(
        worker
            .prepare_start(|| panic!("updates are off"))
            .unwrap()
            .is_none()
    );
}

#[test]
fn a_restart_hint_requires_the_exact_locally_ready_version_once() {
    let (_folder, worker, _) = fixture(true);
    worker.set_state(UpdateState::Ready {
        version: CANDIDATE.into(),
    });

    assert_eq!(worker.receive_restart_hint("0.2.5".into()), None);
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
        Some(launch::Installation::new(config, false)),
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
fn a_cancelled_swap_leaves_the_verified_stage_ready_with_the_error() {
    let (_folder, worker, staged) = fixture(true);
    let version = staged.version;
    worker.set_state(UpdateState::Installing);
    worker.install_failed(
        worker.installation.as_ref().unwrap(),
        worker.enabled_generation().unwrap(),
        version.clone(),
        &crate::UpdateError::Cancelled,
    );
    assert_eq!(worker.snapshot().state, UpdateState::Ready { version });
    assert_eq!(
        worker.snapshot().last_install_error.as_deref(),
        Some(INSTALL_ERROR)
    );
}

/// Local self-check and access errors keep a verified release ready to retry.
#[test]
fn local_install_failures_keep_a_verified_update_ready() {
    let (_folder, worker, staged) = fixture(true);
    let installation = worker.installation.as_ref().unwrap();
    let setup = || exec::setup_error(rustix::io::Errno::AGAIN.into());
    let install = installation.config.install_path.clone();
    for error in [
        crate::UpdateError::SelfCheck(setup()),
        crate::UpdateError::InstalledSelfCheck(setup()),
        crate::preflight::access_error(&install, rustix::io::Errno::MFILE.into()),
        crate::preflight::access_error(&install, rustix::io::Errno::NOSPC.into()),
    ] {
        worker.set_state(UpdateState::Installing);
        worker.install_failed(
            installation,
            worker.enabled_generation().unwrap(),
            staged.version.clone(),
            &error,
        );
        let state = worker.snapshot();
        assert_eq!(
            state.state,
            UpdateState::Ready {
                version: staged.version.clone()
            }
        );
        assert_eq!(state.last_install_error.as_deref(), Some(INSTALL_ERROR));
        assert_eq!(
            install_failure_reason(installation, &staged.version, &error),
            INSTALL_ERROR
        );
    }
    assert!(matches!(
        crate::preflight::access_error(&install, rustix::io::Errno::PERM.into()),
        crate::UpdateError::Blocked(Blocked::NotWritable(path)) if path == install
    ));
}

#[tokio::test]
async fn stopping_cancels_a_restart_waiting_behind_a_blocked_check() {
    let (_folder, worker, _) = fixture(true);
    let generation = worker.enabled_generation().unwrap();
    let _checking = worker.operation.lock().await;
    let request = worker.install(
        CANDIDATE.into(),
        InstallAction::Restart {
            approved: 0,
            desktop: None,
        },
        |_| -> Result<fn(bool), _> { panic!("a stopped worker must not reserve admission") },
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

#[tokio::test]
async fn an_extracted_appimage_with_only_appdir_checks_without_staging() {
    use crate::test_support::{Reply, Stub};

    let server = Stub::start();
    let source = crate::Source::custom(&server.base, &server.base, "o/r");
    let target = Target::new(Platform::Linux, Arch::X64).unwrap();
    let folder = tempfile::tempdir().unwrap();
    let appdir = folder.path().join("appimage_extracted_fixture");
    fs::create_dir(&appdir).unwrap();
    let staging = folder.path().join("stage");
    let config =
        Config::new(App::Ensemblr, CURRENT, target, &appdir, &staging).with_source(source.clone());
    let installation = launch::Installation::new(config, true);
    let worker = Updates::with_installation(Some(installation), true, UpdatePolicy::SelfUpdating);
    let document =
        crate::FeedDocument::for_release(&source, App::Ensemblr, CANDIDATE, target, "", None)
            .unwrap();
    server.route("/repos/o/r/releases?per_page=30", Reply::ok(
        r#"[{"tag_name":"v0.3.0","draft":false,"prerelease":false,"assets":[{"name":"update-linux-x64.json"}]}]"#,
    ));
    server.route(
        "/o/r/releases/download/v0.3.0/update-linux-x64.json",
        Reply::ok(document.to_json()),
    );

    assert!(
        worker
            .prepare_start(|| panic!("extracted copies cannot swap"))
            .unwrap()
            .is_none()
    );
    worker.check(worker.enabled_generation().unwrap(), None);
    let UpdateState::Blocked {
        reason,
        version,
        release_url,
    } = worker.snapshot().state
    else {
        panic!("the release must be offered as a manual download");
    };
    assert_eq!(reason, UpdateBlocked::ExtractedAppImage);
    assert_eq!(version.as_deref(), Some(CANDIDATE));
    assert_eq!(
        release_url.as_deref(),
        Some(
            "https://github.com/ensemblr-hq/ensemblr/releases/download/v0.3.0/Ensemblr-0.3.0-x86_64.AppImage"
        )
    );
    for action in [
        InstallAction::Restart {
            approved: 0,
            desktop: None,
        },
        InstallAction::Defer,
    ] {
        assert_eq!(
            worker
                .install(
                    CANDIDATE.into(),
                    action,
                    |_| -> Result<fn(bool), _> {
                        panic!("extracted copies cannot reserve admission")
                    },
                    async { panic!("extracted copies cannot send a restart hint") },
                )
                .await,
            UpdateRestart::Unavailable,
        );
    }
    assert!(!staging.exists());
    assert_eq!(server.seen().len(), 2);
}

/// Startup and confirmation tolerate a staging directory blocked for either preference.
#[test]
fn inaccessible_staging_does_not_prevent_serving() {
    for enabled in [true, false] {
        let (_folder, worker, _) = fixture(enabled);
        let staging = &worker.installation.as_ref().unwrap().config.staging_dir;
        fs::set_permissions(staging, fs::Permissions::from_mode(0o500)).unwrap();
        assert!(worker.prepare_start(|| true).unwrap().is_none());
        worker.confirm_started(false);
        assert!(matches!(
            worker.snapshot().state,
            UpdateState::Blocked {
                reason: UpdateBlocked::NotWritable,
                ..
            }
        ));
        fs::set_permissions(staging, fs::Permissions::from_mode(0o700)).unwrap();
    }
}

#[test]
fn a_blocked_install_checks_the_feed_then_links_to_the_new_release() {
    use crate::test_support::{Reply, Stub};

    for (folder_name, staging_link, reason) in [
        ("AppTranslocation", false, UpdateBlocked::Translocated),
        ("read-only", false, UpdateBlocked::NotWritable),
        ("ordinary", true, UpdateBlocked::NotWritable),
    ] {
        if folder_name == "read-only" && rustix::process::geteuid().is_root() {
            continue;
        }
        let scratch = tempfile::tempdir().unwrap();
        let folder = scratch.path().join(folder_name);
        fs::create_dir(&folder).unwrap();
        let image = folder.join("Ensemblr.AppImage");
        fs::write(&image, "original").unwrap();
        let stage = folder.join("stage");
        if staging_link {
            std::os::unix::fs::symlink(scratch.path().join("foreign"), &stage).unwrap();
        }
        let server = Stub::start();
        let source = crate::Source::custom(&server.base, &server.base, "o/r");
        let target = Target::new(Platform::Linux, Arch::X64).unwrap();
        let document =
            crate::FeedDocument::for_release(&source, App::Ensemblr, CANDIDATE, target, "", None)
                .unwrap();
        server.route("/repos/o/r/releases?per_page=30", Reply::ok(
            r#"[{"tag_name":"v0.3.0","draft":false,"prerelease":false,"assets":[{"name":"update-linux-x64.json"}]}]"#,
        ));
        server.route(
            "/o/r/releases/download/v0.3.0/update-linux-x64.json",
            Reply::ok(document.to_json()),
        );
        let config =
            Config::new(App::Ensemblr, CURRENT, target, &image, &stage).with_source(source);
        let worker = Updates::with_installation(
            Some(launch::Installation::new(config, false)),
            true,
            UpdatePolicy::SelfUpdating,
        );
        if folder_name == "read-only" {
            fs::set_permissions(&folder, fs::Permissions::from_mode(0o500)).unwrap();
        }
        worker.check(worker.enabled_generation().unwrap(), None);
        fs::set_permissions(&folder, fs::Permissions::from_mode(0o700)).unwrap();
        assert_eq!(server.seen().len(), 2);
        assert!(matches!(
            worker.snapshot().state,
            UpdateState::Blocked { reason: found, version: Some(version), release_url: Some(link) }
                if found == reason && version == CANDIDATE && link.ends_with("Ensemblr-0.3.0-x86_64.AppImage")
        ));
        assert_eq!(stage.is_symlink(), staging_link);
        assert!(!stage.join("update.lock").exists());
    }
}

/// A preference change on disk supersedes the worker's cached preference before a swap.
#[test]
fn swap_reads_the_latest_preference() {
    let (folder, mut worker, staged) = fixture(true);
    let path = folder.path().join("preference");
    fs::write(&path, "on").unwrap();
    Arc::get_mut(&mut worker).unwrap().preference = Some((path.clone(), |path| {
        fs::read_to_string(path).is_ok_and(|value| value == "on")
    }));
    let generation = worker.enabled_generation().unwrap();
    fs::write(&path, "off").unwrap();
    assert!(!worker.permit_swap(
        generation,
        InstallAction::Restart {
            approved: 0,
            desktop: None
        },
        &Cell::new(false)
    ));
    assert!(staged.path.exists());
    assert_eq!(*worker.swap.borrow(), Swap::Idle);
}

#[test]
fn staged_verification_retries_descriptor_exhaustion_but_not_io_failure() {
    use rustix::io::Errno;

    assert!(
        checking::usable_stage::<bool>(Err(crate::UpdateError::Io(Errno::MFILE.into()))).is_err()
    );
    assert!(
        !checking::usable_stage::<bool>(Err(crate::UpdateError::Io(Errno::IO.into()))).unwrap()
    );
}

#[test]
fn deferred_install_survives_descriptor_exhaustion_but_not_io_failure() {
    use rustix::io::Errno;

    let (_folder, worker, staged) = fixture(true);
    let installation = worker.installation.as_ref().unwrap();
    let updater = installation.updater().unwrap();
    updater.defer_install(&staged).unwrap();
    for (error, retained) in [
        (crate::UpdateError::SelfCheck(Errno::MFILE.into()), true),
        #[cfg(target_os = "macos")]
        (security_status(100_024), true),
        (crate::UpdateError::SelfCheck(Errno::IO.into()), false),
    ] {
        let relaunch = worker
            .prepare_deferred(installation, &updater, |candidate| {
                assert_eq!(candidate, &staged);
                Err(error)
            })
            .unwrap();
        assert!(relaunch.is_none());
        assert_eq!(updater.deferred_install().unwrap().is_some(), retained);
    }
}

/// Constructs a Security.framework rejection with the supplied `OSStatus`.
#[cfg(target_os = "macos")]
fn security_status(status: i32) -> crate::UpdateError {
    crate::mac::MacError::Rejected(security_framework::base::Error::from_code(status)).into()
}

#[cfg(target_os = "macos")]
#[test]
fn wrapped_descriptor_exhaustion_is_a_check_error_and_missing_code_is_unusable() {
    assert!(checking::usable_stage::<bool>(Err(security_status(100_024))).is_err());
    assert!(checking::usable_stage::<bool>(Err(security_status(100_012))).is_err());
    assert!(!checking::usable_stage::<bool>(Err(security_status(-67_048))).unwrap());
    assert!(!checking::usable_stage::<bool>(Err(security_status(-67_068))).unwrap());
}

#[test]
fn stage_io_errors_keep_the_offer_unless_missing_or_refused() {
    use rustix::io::Errno;

    for (errno, retryable) in [
        (Errno::IO, true),
        (Errno::NOENT, false),
        (Errno::ACCESS, false),
    ] {
        assert_eq!(
            retryable_stage_error(&crate::UpdateError::Io(errno.into())),
            retryable,
            "{errno}"
        );
    }
}

#[cfg(target_os = "macos")]
#[test]
fn wrapped_descriptor_exhaustion_and_inconclusive_rejections_keep_the_offer() {
    let (_folder, worker, staged) = fixture(true);
    let installation = worker.installation.as_ref().unwrap();
    let generation = worker.enabled_generation().unwrap();
    let ready = UpdateState::Ready {
        version: staged.version.clone(),
    };
    for status in [100_024, -67_048, -67_068] {
        assert!(retryable_stage_error(&security_status(status)), "{status}");
        worker.set_state(ready.clone());
        worker.install_failed(
            installation,
            generation,
            staged.version.clone(),
            &security_status(status),
        );
        assert_eq!(worker.snapshot().state, ready, "{status}");
        assert_eq!(
            worker.snapshot().last_install_error.as_deref(),
            Some(INSTALL_ERROR)
        );
    }
}

#[test]
fn a_failed_deferred_install_does_not_repeat_at_every_start() {
    let (_folder, worker, staged) = fixture(true);
    let installation = worker.installation.as_ref().unwrap();
    let updater = installation.updater().unwrap();
    updater.defer_install(&staged).unwrap();
    assert!(updater.deferred_install().unwrap().is_some());
    assert!(worker.prepare_start(|| true).unwrap().is_none());
    assert!(matches!(
        worker.snapshot().state,
        UpdateState::Failed { .. }
    ));
    assert!(updater.deferred_install().unwrap().is_none());
    assert!(staged.path.exists());
}

/// An unchanged feed must not leave a revalidated staged update hidden behind Failed.
#[test]
fn checking_after_a_failure_restores_the_verified_stage() {
    use crate::test_support::{Reply, Stub};

    let (_folder, mut worker, _) = fixture(true);
    let server = Stub::start();
    let etag = "\"same-release-list\"";
    server.route(
        "/repos/o/r/releases?per_page=30",
        Reply::ok("[]").with_etag(etag),
    );
    let installation = Arc::get_mut(&mut worker)
        .unwrap()
        .installation
        .as_mut()
        .unwrap();
    installation.config = installation
        .config
        .clone()
        .with_source(crate::Source::custom(&server.base, &server.base, "o/r"));
    worker.set_state(failed(&crate::UpdateError::Cancelled));
    let generation = worker.enabled_generation().unwrap();
    assert_eq!(
        worker.check(generation, Some(etag.into())).as_deref(),
        Some(etag)
    );
    assert_eq!(
        worker.snapshot().state,
        UpdateState::Ready {
            version: CANDIDATE.into()
        }
    );
}

#[test]
fn checking_the_same_release_preserves_a_ready_offer_with_a_missing_signature() {
    use crate::test_support::{Reply, Stub};

    let (_folder, mut worker, staged) = fixture(true);
    let server = Stub::start();
    let source = crate::Source::custom(&server.base, &server.base, "o/r");
    let installation = Arc::get_mut(&mut worker)
        .unwrap()
        .installation
        .as_mut()
        .unwrap();
    let document = crate::FeedDocument::for_release(
        &source,
        App::Ensemblr,
        CANDIDATE,
        installation.config.target,
        "",
        None,
    )
    .unwrap();
    let etag = "\"same-release\"";
    server.route("/repos/o/r/releases?per_page=30", Reply::ok(
        r#"[{"tag_name":"v0.3.0","draft":false,"prerelease":false,"assets":[{"name":"update-linux-x64.json"}]}]"#,
    ).with_etag(etag));
    server.route(
        "/o/r/releases/download/v0.3.0/update-linux-x64.json",
        Reply::ok(document.to_json()),
    );
    installation.config = installation.config.clone().with_source(source);
    let updater = installation.updater().unwrap();
    assert!(updater.verified_staged(CANDIDATE).unwrap());
    let ready = UpdateState::Ready {
        version: CANDIDATE.into(),
    };
    worker.set_state(ready.clone());
    fs::remove_file(staged.path.with_added_extension("minisig")).unwrap();
    assert!(matches!(
        updater.verified_staged(CANDIDATE),
        Err(crate::UpdateError::Io(error)) if error.kind() == std::io::ErrorKind::NotFound
    ));

    let result = worker.check(worker.enabled_generation().unwrap(), None);
    assert_eq!(worker.snapshot().state, ready);
    assert!(staged.path.is_file());
    assert_eq!(server.seen().len(), 2);
    assert_eq!(result.as_deref(), Some(etag));
}
