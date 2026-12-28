use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::sync::Arc;
use std::time::Duration;

use ensemblr_base::build::UpdatePolicy;

use super::*;
use crate::daemon::tests::point_at_stub;
use crate::marker;
use crate::{App, Arch, Config, Platform, Target};

/// Makes an exchanged transaction for the owning and a foreign daemon instance.
fn fixture(rollback: bool) -> (tempfile::TempDir, Installed, Arc<Updates>, Arc<Updates>) {
    fixture_at_mode(rollback, 0o700)
}

/// Exchanges scratch copies with an original set to `mode`.
fn fixture_at_mode(
    rollback: bool,
    mode: u32,
) -> (tempfile::TempDir, Installed, Arc<Updates>, Arc<Updates>) {
    let scratch = tempfile::tempdir().unwrap();
    let stage = scratch.path().join("stage");
    let path = scratch.path().join("App");
    crate::layout::PrivateDir::open(&stage, true).unwrap();
    crate::layout::PrivateDir::open(&stage, false)
        .unwrap()
        .child(std::path::Path::new("ready"), true)
        .unwrap();
    let target = Target::new(Platform::Linux, Arch::X64).unwrap();
    let candidate = stage
        .join("ready")
        .join(App::Ensemblr.artifact_name("2.0.0", target));
    fs::write(
        &path,
        "#!/bin/sh\nprintf '%s' '{\"schema\":1,\"version\":\"1.0.0\"}'\n",
    )
    .unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(mode)).unwrap();
    fs::write(&candidate, "candidate").unwrap();
    let updater = Updater::new(Config::new(App::Ensemblr, "2.0.0", target, &path, &stage)).unwrap();
    let worker = |name: &str| {
        let directory = scratch.path().join(name);
        fs::create_dir(&directory).unwrap();
        let installation = launch::Installation::new(
            Config::new(App::Ensemblr, "2.0.0", target, &path, &stage),
            false,
        )
        .with_instance(&directory, &directory.join("socket"));
        Updates::with_installation(Some(installation), false, UpdatePolicy::SelfUpdating)
    };
    let owner = worker("owner");
    let foreign = worker("foreign");
    let mut record = Marker::new("2.0.0", &candidate).unwrap();
    let (device, inode) = marker::identity(&path).unwrap();
    record.old_dev = Some(device);
    record.old_ino = Some(inode);
    record.old_version = "1.0.0".into();
    crate::test_support::stamp_images(&mut record, &path, &candidate);
    record.owner = owner.installation.as_ref().unwrap().owner.clone();
    record.rollback = rollback;
    let lock = updater.layout.lock().unwrap();
    let installed = Installed::swap(&updater.layout, record, &lock).unwrap();
    (scratch, installed, owner, foreign)
}

/// Starts `worker` with the supplied boot identity and no deferral.
fn start(worker: &Updates, boot: &str) -> Option<Relaunch> {
    let installation = worker.installation.as_ref().unwrap();
    worker
        .prepare_owned(
            installation,
            &installation.updater().unwrap(),
            &|| true,
            || boot.to_owned(),
            START_LIMIT,
        )
        .unwrap()
}

#[test]
fn a_real_candidate_crash_or_hang_rolls_back_on_its_next_start() {
    for mode in ["crash", "hang"] {
        let (scratch, installed, _, _) = fixture_at_mode(true, 0o775);
        let run = || {
            std::process::Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "daemon::startup::tests::probation_fixture_child",
                    "--nocapture",
                ])
                .env("ENSEMBLR_PROBATION_TEST_ROOT", scratch.path())
                .env("ENSEMBLR_PROBATION_TEST_MODE", mode)
                .output()
                .unwrap()
        };
        let first = run();
        assert_eq!(
            first.status.code(),
            Some(if mode == "hang" { 1 } else { 2 }),
            "{first:?}"
        );
        assert!(installed.matches_candidate().unwrap());
        assert_eq!(attempt(&installed).as_deref(), Some("fixture boot"));
        let second = run();
        assert!(second.status.success(), "{second:?}");
        assert!(String::from_utf8_lossy(&second.stdout).contains("1.0.0"));
        assert!(
            installed
                .matches_backup(installed.layout.install_path())
                .unwrap()
        );
        assert!(!installed.layout.marker().exists());
        assert!(crate::transaction::was_rolled_back(&installed.layout, "2.0.0").unwrap());
    }
}

/// The attempt the marker of `installed` records, which must be there.
/// Returns it.
fn attempt(installed: &Installed) -> Option<String> {
    marker::read(&installed.layout.marker())
        .unwrap()
        .unwrap()
        .attempt
}

#[test]
fn probation_fixture_child() {
    let Some(root) = std::env::var_os("ENSEMBLR_PROBATION_TEST_ROOT").map(std::path::PathBuf::from)
    else {
        return;
    };
    let target = Target::new(Platform::Linux, Arch::X64).unwrap();
    let install = Config::new(
        App::Ensemblr,
        "2.0.0",
        target,
        &root.join("App"),
        &root.join("stage"),
    );
    let data = root.join("owner");
    let locks = [data.join("socket.lock"), data.join("data.lock")].map(|path| {
        let lock = fs::File::create(path).unwrap();
        lock.try_lock().unwrap();
        lock
    });
    let worker = Updates::with_installation(
        Some(launch::Installation::new(install, false).with_instance(&data, &data.join("socket"))),
        true,
        UpdatePolicy::SelfUpdating,
    );
    let installation = worker.installation.as_ref().unwrap();
    let next = worker
        .prepare_owned(
            installation,
            &installation.updater().unwrap(),
            &|| true,
            || "fixture boot".into(),
            Duration::from_millis(100),
        )
        .unwrap();
    if let Some(next) = next {
        drop(locks);
        panic!("fixture exec returned: {:?}", next.run(|_, _| Ok(())));
    }
    if std::env::var("ENSEMBLR_PROBATION_TEST_MODE").as_deref() == Ok("crash") {
        std::process::exit(2);
    }
    std::thread::sleep(crate::test_support::PATIENCE);
    panic!("the probation deadline did not end the fixture");
}

#[test]
fn only_the_owner_claims_or_rolls_back_its_unconfirmed_candidate() {
    let (_scratch, installed, owner, foreign) = fixture(true);
    assert!(start(&foreign, "boot-a").is_none());
    assert!(attempt(&installed).is_none());
    assert!(start(&owner, "boot-a").is_none());
    drop(owner.gate().probation.take());
    assert!(start(&foreign, "boot-a").is_none());
    assert!(installed.matches_candidate().unwrap());
    assert!(start(&owner, "boot-a").is_some());
    assert!(
        installed
            .matches_backup(installed.layout.install_path())
            .unwrap()
    );
    assert!(!installed.layout.marker().exists());
}

#[test]
fn reboot_and_clean_stop_each_allow_another_start() {
    let (_scratch, installed, owner, _) = fixture(true);
    assert!(start(&owner, "boot-a").is_none());
    drop(owner.gate().probation.take());
    assert!(start(&owner, "boot-b").is_none());
    owner.confirm_started(true);
    assert!(attempt(&installed).is_none());
    assert!(start(&owner, "boot-b").is_none());
    owner.confirm_started(false);
    assert!(!installed.layout.marker().exists());
}

#[test]
fn different_formats_never_start_probation_or_roll_back() {
    let (_scratch, installed, owner, _) = fixture(false);
    for _ in 0..2 {
        assert!(start(&owner, "boot-a").is_none());
        assert!(owner.gate().probation.take().unwrap().timer.is_none());
        assert!(attempt(&installed).is_none());
        assert!(installed.matches_candidate().unwrap());
    }
}

#[test]
fn startup_serves_without_touching_untrusted_staging_records() {
    use std::os::unix::fs::symlink;

    for name in [
        "pending-install",
        "rolled-back.json",
        "update.lock",
        "ready",
    ] {
        for problem in ["group writable", "world writable", "symlink", "wrong type"] {
            let (scratch, installed, owner, _) = fixture(true);
            let entry = installed.layout.staging().join(name);
            if name == "ready" {
                if !entry.exists() {
                    fs::create_dir(&entry).unwrap();
                }
            } else if !entry.exists() {
                fs::write(&entry, "").unwrap();
            }
            let sentinel = scratch.path().join("sentinel");
            fs::write(&sentinel, "keep").unwrap();
            match problem {
                "group writable" | "world writable" => {
                    let mode = if problem == "group writable" {
                        0o720
                    } else {
                        0o702
                    };
                    fs::set_permissions(&entry, fs::Permissions::from_mode(mode)).unwrap();
                }
                "symlink" | "wrong type" => {
                    crate::swap::remove_any(&entry).unwrap();
                    if problem == "symlink" {
                        symlink(&sentinel, &entry).unwrap();
                    } else if name == "ready" {
                        fs::write(&entry, "").unwrap();
                    } else {
                        fs::create_dir(&entry).unwrap();
                    }
                }
                _ => unreachable!(),
            }
            let before = entry.symlink_metadata().unwrap();
            refuses_staging(&owner);
            assert_eq!(
                marker::identity(&entry).unwrap().1,
                std::os::unix::fs::MetadataExt::ino(&before)
            );
            assert_eq!(fs::read_to_string(sentinel).unwrap(), "keep");
            assert!(installed.matches_candidate().unwrap());
        }
    }
}

/// Starts `owner` over staging it can't trust: nothing may swap, and the
/// confirmed start reports the staging as not writable.
fn refuses_staging(owner: &Updates) {
    assert!(
        owner
            .prepare_start(|| panic!("untrusted staging cannot swap"))
            .unwrap()
            .is_none()
    );
    owner.confirm_started(false);
    assert!(matches!(
        owner.snapshot().state,
        UpdateState::Blocked {
            reason: UpdateBlocked::NotWritable,
            ..
        }
    ));
}

/// A lock with unexpected contents is never acquired or used as recovery evidence.
#[test]
fn startup_ignores_a_nonempty_staging_lock() {
    for name in ["update.lock", "download.lock"] {
        let (_scratch, installed, owner, _) = fixture(true);
        let lock = installed.layout.staging().join(name);
        let marker = installed.layout.marker();
        let before = fs::read(&marker).unwrap();
        fs::write(&lock, "leave me").unwrap();
        refuses_staging(&owner);
        assert_eq!(fs::read_to_string(&lock).unwrap(), "leave me");
        assert_eq!(fs::read(&marker).unwrap(), before);
    }
}

/// A reboot can assign a different device number without changing either copy.
#[test]
fn an_attempt_can_roll_back_after_the_device_number_changes() {
    let (_scratch, mut installed, owner, _) = fixture(true);
    crate::test_support::change_recorded_device(&mut installed.marker);
    installed
        .layout
        .lock()
        .unwrap()
        .arm(&installed.marker)
        .unwrap();
    assert!(start(&owner, "new boot").is_none());
    drop(owner.gate().probation.take());
    assert!(start(&owner, "new boot").is_some());
    assert!(
        installed
            .matches_backup(installed.layout.install_path())
            .unwrap()
    );
    assert!(!installed.layout.marker().exists());
}

/// Both kinds of inactive marker can be left for a later writable startup.
#[test]
fn an_inactive_marker_that_cannot_be_cleared_does_not_block_startup() {
    if rustix::process::geteuid().is_root() {
        return;
    }
    for manual in [true, false] {
        let (_scratch, installed, owner, _) = fixture(true);
        let lock = installed.layout.lock().unwrap();
        if manual {
            let path = installed.layout.install_path();
            fs::rename(path, path.with_extension("other")).unwrap();
            fs::write(path, "manual install").unwrap();
        } else {
            installed.exchange(&lock).unwrap();
        }
        drop(lock);
        let staging = installed.layout.staging();
        fs::set_permissions(staging, fs::Permissions::from_mode(0o500)).unwrap();
        assert!(owner.prepare_start(|| true).unwrap().is_none());
        assert!(matches!(
            owner.snapshot().state,
            UpdateState::Blocked { .. }
        ));
        fs::set_permissions(staging, fs::Permissions::from_mode(0o700)).unwrap();
        assert!(installed.layout.marker().exists());
        assert!(owner.prepare_start(|| true).unwrap().is_none());
        assert!(!installed.layout.marker().exists());
    }
}

#[test]
fn an_incomplete_marker_never_records_an_attempt() {
    for field in ["old_stamp", "new_stamp", "changed"] {
        let (_scratch, installed, owner, _) = fixture(true);
        let path = installed.layout.marker();
        let mut value = serde_json::to_value(&installed.marker).unwrap();
        if field == "changed" {
            value["old_stamp"].as_object_mut().unwrap().remove(field);
        } else {
            value.as_object_mut().unwrap().remove(field);
        }
        let bytes = serde_json::to_vec(&value).unwrap();
        fs::write(&path, &bytes).unwrap();
        assert!(owner.prepare_start(|| true).unwrap().is_none());
        assert!(owner.gate().probation.is_none());
        assert_eq!(fs::read(&path).unwrap(), bytes);
    }
}

/// An incomplete record cannot be armed even at the exchange entry point.
#[test]
fn an_incomplete_marker_cannot_be_armed() {
    let (_scratch, installed, _, _) = fixture(true);
    let lock = installed.layout.lock().unwrap();
    lock.clear().unwrap();
    let mut record = Marker::new("3.0.0", &installed.marker.incoming).unwrap();
    record.old_version = "2.0.0".into();
    let (device, inode) = marker::identity(installed.layout.install_path()).unwrap();
    record.old_dev = Some(device);
    record.old_ino = Some(inode);
    assert!(Installed::swap(&installed.layout, record, &lock).is_err());
    assert!(lock.marker().unwrap().is_none());
    assert!(installed.matches_candidate().unwrap());
}

#[test]
fn a_backup_that_cannot_prove_its_version_is_never_restored() {
    let (_scratch, mut installed, owner, _) = fixture(true);
    installed.marker.old_version = "1.0.1".into();
    installed
        .layout
        .lock()
        .unwrap()
        .arm(&installed.marker)
        .unwrap();
    owner.set_enabled(true);
    assert!(start(&owner, "boot-a").is_none());
    drop(owner.gate().probation.take());
    assert!(start(&owner, "boot-a").is_none());
    assert!(installed.matches_candidate().unwrap());
    assert!(!installed.layout.marker().exists());
    assert!(owner.enabled_generation().is_some());
}

#[test]
fn checking_an_up_to_date_feed_preserves_unresolved_rollback_error() {
    use crate::test_support::{Reply, Stub};

    let (_scratch, installed, mut owner, _) = fixture(true);
    let server = Stub::start();
    let etag = "\"up-to-date\"";
    server.route(
        "/repos/o/r/releases?per_page=30",
        Reply::ok(r#"[{"tag_name":"v2.0.0","draft":false,"prerelease":false,"assets":[]}]"#)
            .with_etag(etag),
    );
    point_at_stub(&mut owner, &server);
    owner.set_enabled(true);
    assert!(start(&owner, "boot-a").is_none());
    drop(owner.gate().probation.take());
    fs::set_permissions(
        &installed.marker.incoming,
        fs::Permissions::from_mode(0o600),
    )
    .unwrap();
    assert!(start(&owner, "boot-a").is_none());
    let failure = owner.snapshot().state;
    assert!(matches!(failure, UpdateState::Failed { .. }));

    assert_eq!(
        owner
            .check(owner.enabled_generation().unwrap(), None)
            .as_deref(),
        Some(etag)
    );
    assert_eq!(owner.snapshot().state, failure);

    installed.layout.lock().unwrap().clear().unwrap();
    assert_eq!(
        owner
            .check(owner.enabled_generation().unwrap(), Some(etag.into()))
            .as_deref(),
        Some(etag)
    );
    assert_eq!(owner.snapshot().state, UpdateState::Idle);
}

#[test]
fn a_backup_check_setup_failure_keeps_the_due_rollback() {
    let (_scratch, installed, owner, _) = fixture(true);
    owner.set_enabled(true);
    assert!(start(&owner, "boot-a").is_none());
    drop(owner.gate().probation.take());
    let backup = &installed.marker.incoming;
    let original = fs::read(backup).unwrap();
    fs::set_permissions(backup, fs::Permissions::from_mode(0o600)).unwrap();

    for _ in 0..2 {
        assert!(start(&owner, "boot-a").is_none());
        assert!(matches!(owner.snapshot().state, UpdateState::Failed { .. }));
        assert!(owner.gate().probation.is_none());
        owner.confirm_started(false);
        assert!(installed.matches_candidate().unwrap());
        assert_eq!(fs::read(backup).unwrap(), original);
        assert!(installed.layout.marker().exists());
    }
    assert!(owner.enabled_generation().is_some());
    let updater = owner.installation.as_ref().unwrap().updater().unwrap();
    assert!(updater.staged().unwrap().is_none());
    assert!(installed.layout.marker().exists());
    assert_eq!(fs::read(backup).unwrap(), original);
    assert!(matches!(owner.snapshot().state, UpdateState::Failed { .. }));

    let installation = owner.installation.as_ref().unwrap();
    let identity = installation.owner.as_ref().unwrap();
    let restarted = Updates::with_installation(
        Some(
            launch::Installation::new(installation.config.clone(), false)
                .with_instance(&identity.data, &identity.socket),
        ),
        true,
        UpdatePolicy::SelfUpdating,
    );
    drop(owner);
    assert!(start(&restarted, "boot-b").is_none());
    assert!(restarted.gate().probation.is_some());
    restarted.confirm_started(false);
    assert!(installed.matches_candidate().unwrap());
    assert!(!installed.layout.marker().exists());
    assert_eq!(restarted.snapshot().state, UpdateState::Idle);
}

#[test]
fn a_missing_backup_lets_the_installed_copy_serve() {
    let (_scratch, installed, owner, _) = fixture(true);
    owner.set_enabled(true);
    assert!(start(&owner, "boot-a").is_none());
    drop(owner.gate().probation.take());
    fs::remove_file(&installed.marker.incoming).unwrap();
    assert!(start(&owner, "boot-a").is_none());
    assert!(installed.matches_candidate().unwrap());
    assert!(!installed.layout.marker().exists());
    assert!(!crate::transaction::was_rolled_back(&installed.layout, "2.0.0").unwrap());
    assert!(owner.enabled_generation().is_some());
}

#[test]
fn a_writable_marker_is_required_to_attempt_but_not_to_confirm() {
    if rustix::process::geteuid().is_root() {
        return;
    }
    for compatible in [true, false] {
        let (_scratch, installed, owner, _) = fixture(compatible);
        let stage = installed.layout.staging();
        let installation = owner.installation.as_ref().unwrap();
        let updater = installation.updater().unwrap();
        fs::set_permissions(stage, fs::Permissions::from_mode(0o500)).unwrap();
        let first = owner.prepare_owned(
            installation,
            &updater,
            &|| true,
            || "boot".into(),
            START_LIMIT,
        );
        assert_eq!(first.is_err(), compatible);
        assert!(attempt(&installed).is_none());
        fs::set_permissions(stage, fs::Permissions::from_mode(0o700)).unwrap();
        if compatible {
            assert!(start(&owner, "boot").is_none());
        }
        fs::set_permissions(stage, fs::Permissions::from_mode(0o500)).unwrap();
        owner.confirm_started(false);
        assert!(owner.gate().probation.is_none());
        fs::set_permissions(stage, fs::Permissions::from_mode(0o700)).unwrap();
        assert!(installed.matches_candidate().unwrap());
        assert_eq!(attempt(&installed).is_some(), compatible);
        assert_eq!(start(&owner, "boot").is_some(), compatible);
    }
}

#[test]
fn a_stale_original_hands_over_once_and_a_manual_reinstall_is_left_in_place() {
    let (scratch, installed, candidate, _) = fixture(true);
    let config = &candidate.installation.as_ref().unwrap().config;
    let original = Updates::with_installation(
        Some(
            launch::Installation::new(
                Config {
                    current_version: "1.0.0".into(),
                    ..config.clone()
                },
                false,
            )
            .with_instance(
                &scratch.path().join("owner"),
                &scratch.path().join("owner/socket"),
            ),
        ),
        true,
        UpdatePolicy::SelfUpdating,
    );
    assert!(start(&original, "boot").is_some());
    assert!(start(&candidate, "boot").is_none());
    candidate.confirm_started(false);
    assert!(start(&candidate, "boot").is_none());

    let (_scratch, mut installed_again, owner, _) = fixture(true);
    crate::test_support::change_recorded_device(&mut installed_again.marker);
    installed_again
        .layout
        .lock()
        .unwrap()
        .arm(&installed_again.marker)
        .unwrap();
    let path = installed_again.layout.install_path();
    fs::remove_file(path).unwrap();
    fs::write(path, "manual copy").unwrap();
    assert!(start(&owner, "boot").is_none());
    assert!(!installed_again.layout.marker().exists());
    assert_eq!(fs::read_to_string(path).unwrap(), "manual copy");
    assert!(installed.matches_candidate().unwrap());
}

/// A failed stamp read of the candidate leaves the due rollback intact.
#[test]
fn unreadable_candidate_stamp_preserves_rollback() {
    if rustix::process::geteuid().is_root() {
        return;
    }
    let (_scratch, installed, owner, _) = fixture(true);
    assert!(start(&owner, "boot").is_none());
    drop(owner.gate().probation.take());
    let path = installed.layout.install_path();
    let mode = fs::metadata(path).unwrap().permissions();
    let before = fs::read(installed.layout.marker()).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o000)).unwrap();
    assert!(start(&owner, "boot").is_none());
    fs::set_permissions(path, mode).unwrap();
    assert_eq!(fs::read(installed.layout.marker()).unwrap(), before);
    assert!(start(&owner, "boot").is_some());
    assert!(!installed.layout.marker().exists());
    assert!(crate::transaction::was_rolled_back(&installed.layout, "2.0.0").unwrap());
}

/// A persistent candidate read failure after backup verification leaves recovery pending.
#[test]
fn a_persistent_candidate_read_failure_before_exchange_keeps_serving() {
    if rustix::process::geteuid().is_root() {
        return;
    }
    let (_scratch, installed, owner, _) = fixture(true);
    let lock = installed.layout.lock().unwrap();
    let installation = owner.installation.as_ref().unwrap();
    let backup = installed
        .verify_backup(&lock, |path| installation.inspect(path))
        .unwrap();
    let path = installed.layout.install_path();
    let mode = fs::metadata(path).unwrap().permissions();
    let before = fs::read(installed.layout.marker()).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o000)).unwrap();
    let result =
        owner.recovery_result(owner.rollback_or_relaunch(installation, &installed, &lock, &backup));
    assert!(installed.matches_candidate().is_err());
    fs::set_permissions(path, mode).unwrap();
    assert!(result.unwrap().is_none());
    assert_eq!(fs::read(installed.layout.marker()).unwrap(), before);
    assert!(installed.matches_candidate().unwrap());
    assert!(
        installed
            .matches_backup(&installed.marker.incoming)
            .unwrap()
    );
    assert!(matches!(owner.snapshot().state, UpdateState::Failed { .. }));
}

/// Startup refuses an unrecorded probation attempt and can retry once the marker is writable.
#[test]
fn probation_requires_a_durable_attempt_before_serving() {
    if rustix::process::geteuid().is_root() {
        return;
    }
    let (_scratch, installed, owner, _) = fixture(true);
    let before = fs::read(installed.layout.marker()).unwrap();
    fs::set_permissions(
        installed.layout.staging(),
        fs::Permissions::from_mode(0o500),
    )
    .unwrap();
    let result = owner.prepare_start(|| true);
    fs::set_permissions(
        installed.layout.staging(),
        fs::Permissions::from_mode(0o700),
    )
    .unwrap();
    assert!(matches!(result, Err(UpdateError::Io(_))));
    assert!(owner.gate().probation.is_none());
    assert_eq!(fs::read(installed.layout.marker()).unwrap(), before);
    assert!(owner.prepare_start(|| true).unwrap().is_none());
    assert!(attempt(&installed).is_some());
    assert!(owner.gate().probation.is_some());
}

/// A failed stamp read of the restored original leaves rollback history pending.
#[test]
fn unreadable_original_stamp_preserves_rollback_history() {
    if rustix::process::geteuid().is_root() {
        return;
    }
    let (_scratch, installed, owner, _) = fixture(true);
    let lock = installed.layout.lock().unwrap();
    installed.exchange(&lock).unwrap();
    lock.arm(&Marker {
        rolling_back: true,
        ..installed.marker.clone()
    })
    .unwrap();
    drop(lock);
    let path = installed.layout.install_path();
    let mode = fs::metadata(path).unwrap().permissions();
    let before = fs::read(installed.layout.marker()).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o000)).unwrap();
    assert!(start(&owner, "boot").is_none());
    fs::set_permissions(path, mode).unwrap();
    assert_eq!(fs::read(installed.layout.marker()).unwrap(), before);
    assert!(start(&owner, "boot").is_none());
    assert!(!installed.layout.marker().exists());
    assert!(crate::transaction::was_rolled_back(&installed.layout, "2.0.0").unwrap());
}

/// A restored installation serves with full rollback history and retries on its next check.
#[test]
fn a_restored_original_serves_when_rollback_history_cannot_be_written() {
    use crate::test_support::{Reply, Stub};

    let (_scratch, installed, mut owner, _) = fixture(true);
    let server = Stub::start();
    server.route("/repos/o/r/releases?per_page=30", Reply::ok("[]"));
    point_at_stub(&mut owner, &server);
    owner.set_enabled(true);
    let lock = installed.layout.lock().unwrap();
    installed.exchange(&lock).unwrap();
    lock.arm(&Marker {
        rolling_back: true,
        ..installed.marker.clone()
    })
    .unwrap();
    let full = format!(
        r#"{{"{}":null}}"#,
        "x".repeat(usize::try_from(crate::layout::STATE_LIMIT).unwrap() - 9)
    );
    fs::write(installed.layout.staging().join("rolled-back.json"), full).unwrap();
    drop(lock);

    assert!(start(&owner, "boot").is_none());
    assert!(
        installed
            .matches_backup(installed.layout.install_path())
            .unwrap()
    );
    assert!(installed.layout.marker().exists());
    assert!(!crate::transaction::was_rolled_back(&installed.layout, "2.0.0").unwrap());

    fs::write(installed.layout.staging().join("rolled-back.json"), "{}").unwrap();
    owner.check(owner.enabled_generation().unwrap(), None);
    assert!(!installed.layout.marker().exists());
    assert!(crate::transaction::was_rolled_back(&installed.layout, "2.0.0").unwrap());
}

#[derive(Clone, Copy, Debug)]
enum RecoveryPoint {
    MissingForwardCandidate,
    MissingForwardSignature,
    ManualReinstall,
    FirstStart,
    MissingBackup,
    SameBoot,
    NewBoot,
    Stop,
    Confirm,
    Restored,
}

use RecoveryPoint::{
    Confirm, FirstStart, ManualReinstall, MissingBackup, MissingForwardCandidate,
    MissingForwardSignature, NewBoot, Restored, SameBoot, Stop,
};

#[test]
fn recovery_uses_the_durable_state_and_not_the_update_preference_for_probation() {
    let cases = [
        MissingForwardCandidate,
        MissingForwardSignature,
        ManualReinstall,
        FirstStart,
        MissingBackup,
        SameBoot,
        NewBoot,
        Stop,
        Confirm,
        Restored,
    ];
    for compatible in [true, false] {
        for preference in [Some(true), Some(false), None] {
            for point in cases {
                if matches!(point, Restored) && !compatible {
                    continue;
                }
                let (_scratch, installed, owner, _) = fixture(compatible);
                owner.set_enabled(preference.unwrap_or(false));
                let (new, exec, marked, attempted, failed) =
                    recover_at(&owner, &installed, point, compatible);
                let ctx = (compatible, preference, point);
                assert_eq!(installed.matches_candidate().unwrap(), new, "{ctx:?}");
                assert_eq!(exec.0, exec.1, "{ctx:?}");
                let recovery = marker::read(&installed.layout.marker()).unwrap();
                assert_eq!(recovery.is_some(), marked, "{ctx:?}");
                assert_eq!(
                    recovery.and_then(|record| record.attempt).is_some(),
                    attempted,
                    "{ctx:?}"
                );
                assert_eq!(
                    crate::transaction::was_rolled_back(&installed.layout, "2.0.0").unwrap(),
                    failed,
                    "{ctx:?}"
                );
            }
        }
    }
}

/// Recreates a crash boundary for `owner`'s `installed` update at `point`.
/// `compatible` selects rollback. Returns copy, exec, marker, attempt and failure results.
fn recover_at(
    owner: &Updates,
    installed: &Installed,
    point: RecoveryPoint,
    compatible: bool,
) -> (bool, (bool, bool), bool, bool, bool) {
    if matches!(
        point,
        MissingForwardCandidate | MissingForwardSignature | Restored
    ) {
        let lock = installed.layout.lock().unwrap();
        installed.exchange(&lock).unwrap();
        if matches!(point, Restored) {
            let record = Marker {
                rolling_back: true,
                ..installed.marker.clone()
            };
            lock.arm(&record).unwrap();
        }
        drop(lock);
        if matches!(point, MissingForwardCandidate) {
            fs::remove_file(&installed.marker.incoming).unwrap();
        }
        let exec = start(owner, "boot-a").is_some();
        let restored = matches!(point, Restored);
        return (
            false,
            (exec, false),
            !restored && !compatible && !owner.snapshot().automatic_updates,
            false,
            restored,
        );
    }
    if matches!(point, ManualReinstall) {
        let path = installed.layout.install_path();
        fs::rename(path, path.with_extension("replaced")).unwrap();
        fs::write(path, "manual reinstall").unwrap();
        let exec = start(owner, "boot-a").is_some();
        assert_eq!(fs::read_to_string(path).unwrap(), "manual reinstall");
        return (false, (exec, false), false, false, false);
    }
    let first = start(owner, "boot-a").is_some();
    assert!(!first);
    match point {
        MissingForwardCandidate | MissingForwardSignature | ManualReinstall | Restored => {
            unreachable!()
        }
        FirstStart => (true, (first, false), true, compatible, false),
        Stop => {
            owner.confirm_started(true);
            (true, (first, false), true, false, false)
        }
        Confirm => {
            owner.confirm_started(false);
            (true, (first, false), false, false, false)
        }
        MissingBackup | SameBoot | NewBoot => {
            drop(owner.gate().probation.take());
            if matches!(point, MissingBackup) {
                fs::remove_file(&installed.marker.incoming).unwrap();
            }
            let boot = if matches!(point, NewBoot) {
                "boot-b"
            } else {
                "boot-a"
            };
            let exec = start(owner, boot).is_some();
            let restored = compatible && matches!(point, SameBoot);
            let retired = compatible && matches!(point, SameBoot | MissingBackup);
            (
                !restored,
                (exec, restored),
                !retired,
                compatible && !retired,
                restored,
            )
        }
    }
}

/// Recovers a candidate whose recorded identity matches but contents fail verification.
#[test]
fn a_failed_candidate_check_restores_only_a_verified_compatible_backup() {
    for (rollback, backup) in [
        (true, "verified"),
        (true, "wrong-version"),
        (true, "missing"),
        (true, "wrong-digest"),
        (false, "verified"),
    ] {
        let (_scratch, mut installed, owner, _) = fixture(rollback);
        installed.marker.candidate_digest = Some([0; 32]);
        match backup {
            "wrong-version" => installed.marker.old_version = "1.0.1".into(),
            "missing" => fs::remove_file(&installed.marker.incoming).unwrap(),
            "wrong-digest" => installed.marker.backup_digest = Some([0; 32]),
            _ => {}
        }
        installed
            .layout
            .lock()
            .unwrap()
            .arm(&installed.marker)
            .unwrap();
        let restored = rollback && backup == "verified";
        let relaunch = start(&owner, "boot");
        assert_eq!(relaunch.is_some(), restored);
        assert!(!installed.layout.marker().exists());
        assert_eq!(
            installed
                .matches_backup(installed.layout.install_path())
                .unwrap(),
            restored
        );
        assert!(owner.gate().probation.is_none());
        assert!(start(&owner, "boot").is_none());
    }
}

/// Recovery keeps serving when the marker cannot be armed or retired.
#[test]
fn recovery_serves_with_an_unwritable_marker() {
    if rustix::process::geteuid().is_root() {
        return;
    }
    for rollback in [true, false] {
        let (_scratch, mut installed, owner, _) = fixture(rollback);
        installed.marker.candidate_digest = Some([0; 32]);
        installed
            .layout
            .lock()
            .unwrap()
            .arm(&installed.marker)
            .unwrap();
        let before = fs::read(installed.layout.marker()).unwrap();
        fs::set_permissions(
            installed.layout.staging(),
            fs::Permissions::from_mode(0o500),
        )
        .unwrap();
        let result = owner.prepare_start(|| true);
        fs::set_permissions(
            installed.layout.staging(),
            fs::Permissions::from_mode(0o700),
        )
        .unwrap();
        assert!(result.unwrap().is_none());
        assert_eq!(fs::read(installed.layout.marker()).unwrap(), before);
        assert!(installed.matches_candidate().unwrap());
        assert!(matches!(
            owner.snapshot().state,
            UpdateState::Failed { .. } | UpdateState::Blocked { .. }
        ));
    }
}

/// Both failed checks and due probation relaunch a verified restore despite full history.
#[test]
fn recovery_relaunches_with_full_rollback_history() {
    for failed_check in [true, false] {
        let (_scratch, mut installed, owner, _) = fixture(true);
        if failed_check {
            installed.marker.candidate_digest = Some([0; 32]);
        } else {
            installed.marker.rolling_back = true;
        }
        installed
            .layout
            .lock()
            .unwrap()
            .arm(&installed.marker)
            .unwrap();
        let full = format!(
            r#"{{"{}":null}}"#,
            "x".repeat(usize::try_from(crate::layout::STATE_LIMIT).unwrap() - 9)
        );
        fs::write(installed.layout.staging().join("rolled-back.json"), full).unwrap();
        assert!(owner.prepare_start(|| true).unwrap().is_some());
        assert!(
            installed
                .matches_backup(installed.layout.install_path())
                .unwrap()
        );
        assert!(
            marker::read(&installed.layout.marker())
                .unwrap()
                .unwrap()
                .rolling_back
        );
        assert!(owner.prepare_start(|| true).unwrap().is_none());
        fs::write(installed.layout.staging().join("rolled-back.json"), "{}").unwrap();
        assert!(owner.prepare_start(|| true).unwrap().is_none());
        assert!(!installed.layout.marker().exists());
        assert!(crate::transaction::was_rolled_back(&installed.layout, "2.0.0").unwrap());
    }
}

/// A crash after exchange serves the original even when marker cleanup is refused.
#[test]
fn recovery_serves_after_exchange_with_an_unwritable_marker() {
    if rustix::process::geteuid().is_root() {
        return;
    }
    let (_scratch, installed, owner, _) = fixture(true);
    let lock = installed.layout.lock().unwrap();
    lock.arm(&Marker {
        rolling_back: true,
        ..installed.marker.clone()
    })
    .unwrap();
    installed.exchange(&lock).unwrap();
    drop(lock);
    fs::set_permissions(
        installed.layout.staging(),
        fs::Permissions::from_mode(0o500),
    )
    .unwrap();
    let result = owner.prepare_start(|| true);
    fs::set_permissions(
        installed.layout.staging(),
        fs::Permissions::from_mode(0o700),
    )
    .unwrap();
    assert!(result.unwrap().is_none());
    assert!(
        installed
            .matches_backup(installed.layout.install_path())
            .unwrap()
    );
    assert!(
        marker::read(&installed.layout.marker())
            .unwrap()
            .unwrap()
            .rolling_back
    );
    assert!(owner.prepare_start(|| true).unwrap().is_none());
    assert!(!installed.layout.marker().exists());
}

/// Security.framework read failures preserve candidate and backup recovery records.
#[cfg(target_os = "macos")]
#[test]
fn recovery_keeps_inconclusive_mac_verification() {
    for code in [-36, -67_060, -67_048] {
        let error = UpdateError::Mac(crate::mac::MacError::Rejected(
            security_framework::base::Error::from(code),
        ));
        assert!(inconclusive_verification(&error), "{code}");
    }
    let error = UpdateError::Mac(crate::mac::MacError::Io(std::io::Error::other(
        "unreadable signature",
    )));
    assert!(inconclusive_verification(&error));
    let rejected = UpdateError::Mac(crate::mac::MacError::Rejected(
        security_framework::base::Error::from(-67_062),
    ));
    assert!(!inconclusive_verification(&rejected));
}
