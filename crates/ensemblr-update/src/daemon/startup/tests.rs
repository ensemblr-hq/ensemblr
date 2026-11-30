use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::sync::Arc;

use ensemblr_base::build::UpdatePolicy;

use super::*;
use crate::marker;
use crate::{App, Arch, Config, Platform, Target};

/// Makes an exchanged transaction for the owning and a foreign daemon instance.
fn fixture(rollback: bool) -> (tempfile::TempDir, Installed, Arc<Updates>, Arc<Updates>) {
    let scratch = tempfile::tempdir().unwrap();
    let stage = scratch.path().join("stage");
    let path = scratch.path().join("App");
    crate::layout::PrivateDir::open(&stage, true).unwrap();
    let candidate = stage.join("candidate");
    fs::write(
        &path,
        "#!/bin/sh\nprintf '%s' '{\"schema\":1,\"version\":\"1.0.0\"}'\n",
    )
    .unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
    fs::write(&candidate, "candidate").unwrap();
    let target = Target::new(Platform::Linux, Arch::X64).unwrap();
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
        )
        .unwrap()
}

#[test]
fn only_the_owner_claims_or_rolls_back_its_unconfirmed_candidate() {
    let (_scratch, installed, owner, foreign) = fixture(true);
    assert!(start(&foreign, "boot-a").is_none());
    assert!(
        marker::read(&installed.layout.marker())
            .unwrap()
            .unwrap()
            .attempt
            .is_none()
    );
    assert!(start(&owner, "boot-a").is_none());
    drop(owner.gate().probation.take());
    assert!(start(&foreign, "boot-a").is_none());
    assert!(installed.matches_candidate());
    assert!(start(&owner, "boot-a").is_some());
    assert!(installed.matches_backup(installed.layout.install_path()));
    assert!(!installed.layout.marker().exists());
}

#[test]
fn reboot_and_clean_stop_each_allow_another_start() {
    let (_scratch, installed, owner, _) = fixture(true);
    assert!(start(&owner, "boot-a").is_none());
    drop(owner.gate().probation.take());
    assert!(start(&owner, "boot-b").is_none());
    owner.confirm_started(true);
    assert!(
        marker::read(&installed.layout.marker())
            .unwrap()
            .unwrap()
            .attempt
            .is_none()
    );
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
        assert!(
            marker::read(&installed.layout.marker())
                .unwrap()
                .unwrap()
                .attempt
                .is_none()
        );
        assert!(installed.matches_candidate());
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
        for problem in ["writable", "symlink", "wrong type"] {
            let (scratch, installed, owner, _) = fixture(true);
            let entry = installed.layout.staging().join(name);
            if name == "ready" {
                fs::create_dir(&entry).unwrap();
            } else if !entry.exists() {
                fs::write(&entry, "").unwrap();
            }
            let sentinel = scratch.path().join("sentinel");
            fs::write(&sentinel, "keep").unwrap();
            match problem {
                "writable" => {
                    fs::set_permissions(&entry, fs::Permissions::from_mode(0o722)).unwrap()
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
            assert_eq!(
                marker::identity(&entry).unwrap().1,
                std::os::unix::fs::MetadataExt::ino(&before)
            );
            assert_eq!(fs::read_to_string(sentinel).unwrap(), "keep");
            assert!(installed.matches_candidate());
        }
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

#[test]
fn a_backup_that_cannot_prove_its_version_is_never_restored() {
    let (_scratch, installed, owner, _) = fixture(true);
    assert!(start(&owner, "boot-a").is_none());
    drop(owner.gate().probation.take());
    fs::set_permissions(
        &installed.marker.incoming,
        fs::Permissions::from_mode(0o600),
    )
    .unwrap();
    assert!(start(&owner, "boot-a").is_none());
    assert!(installed.matches_candidate());
    assert!(!installed.layout.marker().exists());
}
