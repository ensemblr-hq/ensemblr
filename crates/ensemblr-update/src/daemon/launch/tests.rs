use std::cell::Cell;
use std::fs;
use std::os::unix::fs::PermissionsExt as _;

use super::*;

/// A bundle-relative launch path is resolved from the process image independently of the cwd.
#[cfg(target_os = "macos")]
#[test]
fn relative_executable_path_uses_the_mapped_process_image() {
    let relative = Path::new("Contents/MacOS/concierge-daemon");
    let actual = crate::mac::resolved_macos_executable(relative).unwrap();
    assert_eq!(
        actual.canonicalize().unwrap(),
        std::env::current_exe().unwrap().canonicalize().unwrap()
    );
}

/// The real probe tracks a living child, then ignores it before and after reaping.
#[test]
fn the_process_probe_ignores_an_exited_child() {
    use rustix::process::{Pid, WaitId, WaitIdOptions, waitid};

    let mut child = Command::new("/bin/sh")
        .args(["-c", "read -r line"])
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    let pid = i32::try_from(child.id()).unwrap();
    let desktop = DesktopProcess::capture(pid).unwrap();
    assert_eq!(DesktopProcess::capture(pid), Some(desktop));
    #[cfg(target_os = "linux")]
    {
        let stat = fs::read_to_string(format!("/proc/{pid}/stat")).unwrap();
        let start_ticks: u64 = stat
            .split_ascii_whitespace()
            .nth(21)
            .unwrap()
            .parse()
            .unwrap();
        assert_eq!(desktop.started, start_ticks);
    }
    drop(child.stdin.take());
    assert!(
        waitid(
            WaitId::Pid(Pid::from_raw(pid).unwrap()),
            WaitIdOptions::EXITED | WaitIdOptions::NOWAIT
        )
        .unwrap()
        .is_some()
    );
    assert_eq!(
        DesktopProcess::capture(pid),
        None,
        "exited child is still unreaped"
    );
    child.wait().unwrap();
    assert_ne!(DesktopProcess::capture(pid), Some(desktop));
}

/// An unidentified desktop gets a full quit window before the app is reopened.
#[test]
fn a_restart_from_an_unidentified_desktop_waits_the_full_limit() {
    let slept = Cell::new(Duration::ZERO);
    wait_for_desktop(
        None,
        |_| panic!("no process to probe"),
        || slept.get(),
        |pause| slept.set(slept.get() + pause),
    );
    assert_eq!(slept.get(), Duration::from_secs(10));
}

/// Reopens after a slow quit, immediately after an early quit or PID reuse,
/// and at the deadline if the same process is still running.
#[test]
fn desktop_wait_tracks_exactly_the_requesting_process() {
    let desktop = DesktopProcess {
        pid: 42,
        started: 7,
    };
    for (replies, expected, limit_ms) in [
        (&[Some(7), Some(7), None][..], 2, 10_000),
        (&[None][..], 0, 10_000),
        (&[Some(8)][..], 0, 10_000),
        (&[Some(7)][..], 2, 150),
    ] {
        let elapsed = Cell::new(Duration::ZERO);
        let checks = Cell::new(0);
        desktop.wait_until_exit(
            Duration::from_millis(limit_ms),
            |pid| {
                assert_eq!(pid, 42);
                let check = checks.get();
                checks.set(check + 1);
                replies[check.min(replies.len() - 1)]
            },
            || elapsed.get(),
            |pause| elapsed.set(elapsed.get() + pause),
        );
        assert_eq!(checks.get(), expected + 1);
        assert_eq!(
            elapsed.get(),
            match limit_ms {
                150 => Duration::from_millis(150),
                _ => DESKTOP_POLL * u32::try_from(expected).unwrap(),
            }
        );
    }
}
use crate::layout::Layout;
use crate::marker;

const EXEC_FIXTURE: &str = "ENSEMBLR_UPDATE_EXEC_TEST_FIXTURE";

/// Swaps two scratch executables using the real atomic exchange.
fn fixture(rollback: bool) -> (tempfile::TempDir, Installed) {
    let folder = tempfile::tempdir().unwrap();
    let app = folder.path().join("App");
    let staging = folder.path().join("stage");
    PrivateDir::open(&staging, true).unwrap();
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
        unsettled: false,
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
            installed.layout.lock().unwrap().arm(&attempted).unwrap();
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
        assert_eq!(installed.matches_candidate().unwrap(), !restored);
        assert_eq!(installed.layout.marker().exists(), !restored);
        assert_eq!(calls.get(), if restored { 2 } else { 1 });
    }
}

/// A full history keeps the rollback marker but still starts the verified original.
#[test]
fn failed_exec_relaunches_the_original_with_full_rollback_history() {
    let (_folder, installed) = fixture(true);
    let full = format!(
        r#"{{"{}":null}}"#,
        "x".repeat(usize::try_from(STATE_LIMIT).unwrap() - 9)
    );
    fs::write(installed.layout.staging().join("rolled-back.json"), full).unwrap();
    let calls = Cell::new(0);
    let result = handoff(installed.clone()).run_with(
        |_, _| Ok(()),
        |command| {
            calls.set(calls.get() + 1);
            let Launch::Binary(path) = command else {
                panic!("expected a scratch binary");
            };
            assert_eq!(
                Command::new(path).output().unwrap().stdout,
                if calls.get() == 1 {
                    b"candidate\n".as_slice()
                } else {
                    b"original\n".as_slice()
                }
            );
            io::Error::other("fixture exec failure")
        },
    );
    assert!(result.is_err());
    assert_eq!(calls.get(), 2);
    installed.verify_original_at_install_path().unwrap();
    assert!(
        marker::read(&installed.layout.marker())
            .unwrap()
            .unwrap()
            .rolling_back
    );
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
    assert!(installed.matches_candidate().unwrap());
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
                    inspect_report(&Launch::Binary(path.to_owned()).self_check()?)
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
