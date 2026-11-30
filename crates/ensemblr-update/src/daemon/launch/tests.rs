use std::cell::Cell;
use std::fs;
use std::os::unix::fs::PermissionsExt as _;

use super::*;
use crate::layout::Layout;
use crate::marker;

const EXEC_FIXTURE: &str = "ENSEMBLR_UPDATE_EXEC_TEST_FIXTURE";

/// Swaps two scratch executables using the real atomic exchange.
fn fixture(rollback: bool) -> (tempfile::TempDir, Installed) {
    let folder = tempfile::tempdir().unwrap();
    let app = folder.path().join("App");
    let staging = folder.path().join("stage");
    crate::layout::PrivateDir::open(&staging, true).unwrap();
    let candidate = staging.join("incoming");
    for (path, label, version) in [
        (&app, "original", "1.0.0"),
        (&candidate, "candidate", "2.0.0"),
    ] {
        fs::write(path, format!("#!/bin/sh\ncase \"$*\" in *--update-self-check*) printf '%s' '{{\"schema\":1,\"version\":\"{version}\"}}';; *) printf '{label}\\n';; esac\n")).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o700)).unwrap();
    }
    let layout = Layout::new(&staging, &app).unwrap();
    let mut marker = marker::Marker::new("2.0.0", &candidate).unwrap();
    let (device, inode) = marker::identity(&app).unwrap();
    marker.old_dev = Some(device);
    marker.old_ino = Some(inode);
    marker.old_version = "1.0.0".into();
    crate::test_support::stamp_images(&mut marker, &app, &candidate);
    marker.owner = Some(Owner {
        uid: 0,
        data: folder.path().to_owned(),
        socket: folder.path().join("socket"),
    });
    marker.rollback = rollback;
    let lock = layout.lock().unwrap();
    let installed = Installed::swap(&layout, marker, &lock).unwrap();
    (folder, installed)
}

/// Creates the exec request for the scratch transaction.
fn handoff(installed: Installed) -> Relaunch {
    Relaunch {
        command: Launch::Binary(installed.layout.install_path().to_owned()),
        restore_command: Some(Launch::Binary(installed.marker.incoming.clone())),
        installed: Some(installed),
        durability_failed: false,
    }
}

#[test]
fn failed_exec_only_restores_an_unclaimed_compatible_copy() {
    for (rollback, claim) in [(true, false), (true, true), (false, false)] {
        let (_folder, installed) = fixture(rollback);
        if claim {
            let attempted = marker::Marker {
                attempt: Some("this boot".into()),
                ..installed.marker.clone()
            };
            marker::arm(&installed.layout.marker(), &attempted).unwrap();
        }
        let calls = Cell::new(0);
        let result = handoff(installed.clone()).run_with(
            |_, _| Ok(()),
            |_| {
                calls.set(calls.get() + 1);
                io::Error::other("fixture exec failure")
            },
        );
        assert!(result.is_err());
        let restored = rollback && !claim;
        assert_eq!(installed.matches_candidate(), !restored);
        assert_eq!(installed.layout.marker().exists(), !restored);
        assert_eq!(calls.get(), if restored { 2 } else { 1 });
    }
}

#[test]
fn failed_exec_leaves_recovery_to_the_daemon_that_took_either_instance_lock() {
    let (_folder, installed) = fixture(true);
    let calls = Cell::new(0);
    let result = handoff(installed.clone()).run_with(
        |_, _| Err::<(), _>(io::ErrorKind::WouldBlock.into()),
        |_| {
            calls.set(calls.get() + 1);
            io::Error::other("fixture exec failure")
        },
    );
    assert_eq!(result.unwrap_err().kind(), io::ErrorKind::WouldBlock);
    assert_eq!(calls.get(), 1);
    assert!(installed.matches_candidate());
    assert_eq!(
        marker::read(&installed.layout.marker()).unwrap(),
        Some(installed.marker)
    );
}

#[test]
fn the_real_exec_runs_the_new_copy_then_the_restored_copy() {
    let (_folder, installed) = fixture(true);
    for result in ["candidate", "original"] {
        let output = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "daemon::launch::tests::fixture_exec_child",
                "--nocapture",
            ])
            .env(EXEC_FIXTURE, installed.layout.install_path())
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        assert!(
            String::from_utf8(output.stdout)
                .unwrap()
                .lines()
                .any(|line| line == result)
        );
        if result == "candidate" {
            let lock = installed.layout.lock().unwrap();
            let verified = installed
                .verify_backup(&lock, |path| {
                    inspect_report(
                        &Launch::Binary(path.to_owned()).self_check(path.parent().unwrap())?,
                    )
                })
                .unwrap();
            installed.rollback(&lock, &verified).unwrap();
        }
    }
}

#[test]
fn fixture_exec_child() {
    if let Some(path) = std::env::var_os(EXEC_FIXTURE) {
        panic!("exec returned: {}", Launch::Binary(path.into()).exec());
    }
}
