use std::fs;
use std::sync::Arc;

use ensemblr_base::build::UpdatePolicy;

use super::*;
use crate::{App, Arch, Config, Platform, Target};

/// Makes an exchanged transaction for the owning and a foreign daemon instance.
fn fixture(rollback: bool) -> (tempfile::TempDir, Installed, Arc<Updates>, Arc<Updates>) {
    let scratch = tempfile::tempdir().unwrap();
    let stage = scratch.path().join("stage");
    let path = scratch.path().join("App");
    fs::create_dir(&stage).unwrap();
    let candidate = stage.join("candidate");
    fs::write(&path, "original").unwrap();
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
    let mut record = marker::Marker::new("2.0.0", &candidate).unwrap();
    let (device, inode) = marker::identity(&path).unwrap();
    record.old_dev = Some(device);
    record.old_ino = Some(inode);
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
