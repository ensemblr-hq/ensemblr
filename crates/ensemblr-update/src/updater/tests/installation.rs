//! Installing, relaunching and recovering signed scratch AppImage files.

use super::*;

/// The exchanged AppImage retains both the old mode and its supplementary group.
#[test]
fn a_shared_appimage_keeps_its_group_on_exchange() {
    use std::os::unix::fs::MetadataExt as _;
    let rig = Rig::new("0.2.6");
    let candidate = rig.staged();
    let original = rig.install_path();
    let staged_group = fs::metadata(&candidate.path).unwrap().gid();
    let Some(group) = rustix::process::getgroups()
        .unwrap()
        .into_iter()
        .find(|group| {
            group.as_raw() != staged_group
                && std::os::unix::fs::chown(&original, None, Some(group.as_raw())).is_ok()
        })
    else {
        return;
    };
    fs::set_permissions(&original, fs::Permissions::from_mode(0o775)).unwrap();
    install_fixture(&rig.updater, &candidate).unwrap();
    let installed = fs::metadata(&original).unwrap();
    assert_eq!(installed.gid(), group.as_raw());
    assert_eq!(installed.mode() & 0o7777, 0o775);
}

/// Both entry points retain a good release on a local failure and retire a bad one.
#[test]
fn only_candidate_failures_retire_a_release() {
    for finishing in [false, true] {
        for own_failure in [false, true] {
            let rig = Rig::new("0.2.6");
            let staged = rig.staged();
            let good = |path: &Path| {
                Ok(if path == staged.path {
                    report("0.3.0", 2)
                } else {
                    report("0.2.6", 1)
                })
            };
            let check = |path: &Path| {
                if path != staged.path {
                    return good(path);
                }
                Err(if own_failure {
                    io::Error::from(rustix::io::Errno::NOEXEC)
                } else {
                    io::Error::other(crate::inspect::CheckSetup(rustix::io::Errno::AGAIN.into()))
                })
            };
            let pending = if finishing {
                let installed = rig
                    .updater
                    .install_for(&staged, fixture_owner(&rig.updater), false, good, || true)
                    .unwrap();
                installed
                    .exchange(&installed.layout.lock().unwrap())
                    .unwrap();
                assert!(
                    rig.updater
                        .finish_install(&installed, None, check, || true)
                        .is_err()
                );
                Some(installed.marker)
            } else {
                assert!(
                    rig.updater
                        .install_for(&staged, fixture_owner(&rig.updater), false, check, || true)
                        .is_err()
                );
                None
            };
            assert_eq!(
                rig.updater.was_rolled_back(&staged.version).unwrap(),
                own_failure
            );
            let lock = rig.updater.layout.lock().unwrap();
            assert_eq!(lock.marker().unwrap(), pending.filter(|_| !own_failure));
            assert_eq!(text(&rig.install_path()), "old");
        }
    }
}

/// Reports the copy at `staged` as `0.3.0` in a newer format than any other.
/// Returns the inspector.
fn inspector(
    staged: &Path,
) -> impl Fn(&Path) -> io::Result<crate::inspect::CopyReport> + Copy + '_ {
    move |path| {
        Ok(if path == staged {
            report("0.3.0", 2)
        } else {
            report("0.2.6", 1)
        })
    }
}

/// Installs a fresh rig's staged `0.3.0` over its `0.2.6` and exchanges the
/// two copies. Returns the rig, the staged update and the installation.
fn exchanged() -> (Rig, Staged, Installed) {
    let rig = Rig::new("0.2.6");
    let staged = rig.staged();
    let installed = rig
        .updater
        .install_for(
            &staged,
            fixture_owner(&rig.updater),
            false,
            inspector(&staged.path),
            || true,
        )
        .unwrap();
    installed
        .exchange(&installed.layout.lock().unwrap())
        .unwrap();
    (rig, staged, installed)
}

/// A missing candidate or signature releases the lane and allows the same release again.
#[test]
fn a_proven_missing_forward_candidate_can_be_downloaded_and_installed_again() {
    for missing_signature in [false, true] {
        let (rig, staged, installed) = exchanged();
        let inspect = inspector(&staged.path);
        let signature = staged.path.with_added_extension("minisig");
        fs::remove_file(if missing_signature {
            &signature
        } else {
            &staged.path
        })
        .unwrap();
        let unrelated = staged.path.with_file_name("unrelated");
        fs::write(&unrelated, "keep").unwrap();

        assert!(
            rig.updater
                .finish_install(&installed, None, inspect, || true)
                .is_err()
        );
        assert!(!installed.layout.marker().exists());
        assert!(!staged.path.exists());
        assert!(!signature.exists());
        assert_eq!(text(&unrelated), "keep");
        assert_eq!(text(&rig.install_path()), "old");
        assert!(!rig.updater.was_rolled_back(&staged.version).unwrap());

        let retried = rig.staged();
        assert_eq!(retried.version, staged.version);
        assert!(
            install_fixture(&rig.updater, &retried)
                .unwrap()
                .matches_candidate()
                .unwrap()
        );
    }
}

/// An error reading the signature during the missing-file check leaves the marker reserved.
#[test]
fn a_forward_missing_file_probe_error_keeps_its_marker() {
    let (rig, staged, installed) = exchanged();
    let inspect = inspector(&staged.path);
    let signature = staged.path.with_added_extension("minisig");
    let result = rig.updater.finish_install(
        &installed,
        None,
        |path| {
            assert_eq!(path, rig.updater.layout.install_path());
            fs::remove_file(&signature).unwrap();
            symlink(signature.with_extension("missing"), &signature).unwrap();
            inspect(path)
        },
        || true,
    );
    assert!(
        matches!(result, Err(UpdateError::Io(error)) if error.raw_os_error() == Some(rustix::io::Errno::LOOP.raw_os_error()))
    );
    assert!(installed.layout.marker().exists());
    assert!(staged.path.exists());
    fs::remove_file(signature).unwrap();
    assert!(!rig.updater.was_rolled_back(&staged.version).unwrap());
}

/// Exercises the staged name through an install and rollback with shared access.
#[test]
fn shared_appimage_permissions_survive_install_recovery_and_rollback() {
    for mode in [0o775, 0o755] {
        let rig = Rig::new("0.2.6");
        let staged = rig.staged();
        fs::set_permissions(rig.install_path(), fs::Permissions::from_mode(mode)).unwrap();
        let installed = rig
            .updater
            .install_for(
                &staged,
                fixture_owner(&rig.updater),
                false,
                |path| {
                    Ok(report(
                        if path == staged.path {
                            "0.3.0"
                        } else {
                            "0.2.6"
                        },
                        1,
                    ))
                },
                || true,
            )
            .unwrap();
        assert_eq!(
            fs::metadata(rig.install_path())
                .unwrap()
                .permissions()
                .mode()
                & 0o7777,
            mode
        );
        let lock = installed.layout.lock().unwrap();
        let backup = installed
            .verify_backup(&lock, |_| Ok(report("0.2.6", 1)))
            .unwrap();
        installed.rollback(&lock, &backup).unwrap();
        assert_eq!(
            fs::metadata(rig.install_path())
                .unwrap()
                .permissions()
                .mode()
                & 0o7777,
            mode
        );
        assert_eq!(text(&rig.install_path()), "old");
        assert!(!installed.layout.marker().exists());
    }
}

/// Refuses an installed link before writing a marker or inspecting its target.
#[test]
fn an_installed_symlink_blocks_the_exchange() {
    let rig = Rig::new("0.2.6");
    let staged = rig.staged();
    let original = rig.install_path();
    let target = original.with_extension("real");
    fs::rename(&original, &target).unwrap();
    symlink(&target, &original).unwrap();
    let error = rig
        .updater
        .install_for(
            &staged,
            fixture_owner(&rig.updater),
            false,
            |_| panic!("a linked install must never run"),
            || true,
        )
        .unwrap_err();
    assert!(matches!(
        error,
        UpdateError::Blocked(Blocked::NotWritable(_))
    ));
    assert_eq!(fs::read_link(&original).unwrap(), target);
    assert!(!rig.updater.layout.marker().exists());
}

/// Refuses foreign ownership before inspecting or arming the original.
#[test]
fn a_foreign_original_blocks_the_exchange_when_the_fixture_can_chown() {
    if !rustix::process::geteuid().is_root() {
        return;
    }
    let rig = Rig::new("0.2.6");
    let staged = rig.staged();
    let original = rig.install_path();
    std::os::unix::fs::chown(&original, Some(1), None).unwrap();
    let error = rig
        .updater
        .install_for(
            &staged,
            fixture_owner(&rig.updater),
            false,
            |_| panic!("a foreign copy must never run"),
            || true,
        )
        .unwrap_err();
    assert!(matches!(
        error,
        UpdateError::Blocked(Blocked::NotWritable(_))
    ));
    assert!(!rig.updater.layout.marker().exists());
}

/// Injects each directory sync failure after the production exchange.
#[test]
fn a_failed_exchange_sync_retains_both_copies_and_the_marker() {
    for at in [1, 2] {
        let rig = Rig::new("0.2.6");
        let staged = rig.staged();
        let installed = install_fixture(&rig.updater, &staged).unwrap();
        let lock = installed.layout.lock().unwrap();
        let mut count = 0;
        let error = installed
            .exchange_with_sync(&lock, |result| {
                count += 1;
                if count == at {
                    Err(io::Error::other("interrupted sync"))
                } else {
                    result
                }
            })
            .unwrap_err();
        assert!(matches!(
            &error,
            UpdateError::AfterExchange(source)
                if matches!(source.as_ref(), UpdateError::Swap(swap::SwapError::Durability { .. }))
        ));
        assert!(error.after_exchange());
        assert_eq!(count, 2);
        assert!(installed.matches_backup(&rig.install_path()).unwrap());
        assert!(installed.marker.is_new_copy(&staged.path).unwrap());
        assert!(lock.marker().unwrap().is_some());
    }
}

/// A failed check of the new copy says the exchange happened and keeps its marker.
#[test]
fn a_failed_check_after_the_exchange_keeps_the_marker() {
    let rig = Rig::new("0.2.6");
    let mut installed = install_fixture(&rig.updater, &rig.staged()).unwrap();
    let lock = installed.layout.lock().unwrap();
    installed.exchange(&lock).unwrap();
    assert!(installed.matches_backup(&rig.install_path()).unwrap());
    installed.marker.candidate_digest = Some([0; 32]);
    let error = installed.finish_forward(&lock, None).unwrap_err();
    assert!(installed.matches_candidate().unwrap());
    assert!(lock.marker().unwrap().is_some());
    assert!(error.after_exchange(), "{error:?}");
}

#[test]
fn the_installed_report_supplies_the_version_floor_and_formats() {
    for (version, formats, swaps, rolls_back) in [
        ("0.2.7", 8, true, true),
        ("0.2.7", 7, true, false),
        ("0.3.0", 8, false, false),
        ("0.3.1", 8, false, false),
    ] {
        let rig = Rig::new("0.2.6");
        let staged = rig.staged();
        let result = rig.updater.install_for(
            &staged,
            fixture_owner(&rig.updater),
            false,
            |copy| {
                Ok(if copy == staged.path {
                    report("0.3.0", 8)
                } else {
                    report(version, formats)
                })
            },
            || true,
        );
        assert_eq!(result.is_ok(), swaps);
        if let Ok(installed) = result {
            assert_eq!(installed.marker.rollback, rolls_back);
            assert_eq!(installed.marker.old_version, version);
        } else {
            assert_eq!(text(&rig.install_path()), "old");
            assert!(!rig.updater.layout.marker().exists());
        }
    }
}

#[test]
fn the_swap_refuses_an_installed_copy_changed_during_the_check_or_before_exchange() {
    for during_check in [true, false] {
        let rig = Rig::new("0.2.6");
        let staged = rig.staged();
        let installed = rig.install_path();
        let installed_path = rig.updater.layout.install_path();
        let replace = || {
            let original = installed.with_extension("original");
            fs::rename(&installed, &original).expect("move the original copy");
            fs::write(&installed, "replacement").expect("replace the installed copy");
        };
        let result = rig.updater.install_for(
            &staged,
            fixture_owner(&rig.updater),
            false,
            |copy| {
                if copy == installed_path && during_check {
                    replace();
                }
                Ok(if copy == installed_path {
                    report("0.2.6", 1)
                } else {
                    report("0.3.0", 1)
                })
            },
            || {
                if !during_check {
                    replace();
                }
                true
            },
        );
        assert!(
            matches!(result, Err(UpdateError::RunningCopyChanged)),
            "{result:?}"
        );
        assert_eq!(text(&installed), "replacement");
        assert!(!rig.updater.layout.marker().exists());
        assert!(staged.path.exists());
    }
}

#[test]
fn an_installed_copy_that_cannot_self_check_is_left_untouched() {
    let rig = Rig::new("0.2.6");
    let staged = rig.staged();
    let result = rig.updater.install_for(
        &staged,
        fixture_owner(&rig.updater),
        false,
        |_| Err(io::Error::other("no self-check mode")),
        || true,
    );
    assert!(matches!(result, Err(UpdateError::InstalledSelfCheck(_))));
    assert_eq!(text(&rig.install_path()), "old");
    assert!(!rig.updater.layout.marker().exists());
}

#[test]
fn a_staged_update_whose_record_points_elsewhere_is_not_installed() {
    let rig = Rig::new("0.2.6");
    let staged = rig.staged();
    let outside = rig.folder.path().join("outside.AppImage");
    fs::copy(&staged.path, &outside).expect("copy");
    let forged = Staged {
        version: staged.version.clone(),
        path: outside,
    };
    assert!(matches!(
        install_fixture(&rig.updater, &forged),
        Err(UpdateError::NothingStaged)
    ));
    let escaping = Staged {
        version: staged.version,
        path: rig
            .folder
            .path()
            .join("staging/ready/../../outside.AppImage"),
    };
    assert!(matches!(
        install_fixture(&rig.updater, &escaping),
        Err(UpdateError::NothingStaged)
    ));
    assert_eq!(text(&rig.install_path()), "old");
}

#[test]
fn a_staged_update_swapped_for_a_symlink_is_not_installed() {
    let rig = Rig::new("0.2.6");
    let staged = rig.staged();
    let elsewhere = rig.folder.path().join("elsewhere.AppImage");
    fs::write(&elsewhere, "not the update").expect("elsewhere");
    fs::remove_file(&staged.path).expect("removed");
    symlink(&elsewhere, &staged.path).expect("symlink");
    assert!(matches!(
        install_fixture(&rig.updater, &staged),
        Err(UpdateError::Io(_))
    ));
    assert!(rig.updater.staged().is_err());
    assert!(staged.path.is_symlink());
    assert_eq!(text(&elsewhere), "not the update");
}

#[test]
fn a_staged_appimage_altered_after_download_fails_the_check_at_install() {
    let rig = Rig::new("0.2.6");
    let staged = rig.staged();
    fs::write(&staged.path, "tampered after the download").expect("tampered");
    fs::set_permissions(&staged.path, fs::Permissions::from_mode(0o755)).expect("chmod");
    let result = install_fixture(&rig.updater, &staged);
    assert!(
        matches!(result, Err(UpdateError::Verify(VerifyError::Mismatch(_)))),
        "{result:?}"
    );
    assert_eq!(text(&rig.install_path()), "old");
    assert_eq!(
        marker::read(&rig.updater.layout.marker()).expect("read"),
        None
    );
}

#[test]
fn a_staged_appimage_with_another_releases_signature_beside_it_fails_the_check_at_install() {
    let rig = Rig::new("0.2.6");
    let staged = rig.staged();
    fs::write(
        staged.path.with_added_extension("minisig"),
        OLD_VERSIONS_SIGNATURE,
    )
    .expect("swapped");
    let result = install_fixture(&rig.updater, &staged);
    assert!(
        matches!(
            result,
            Err(UpdateError::Verify(VerifyError::WrongFile { .. }))
        ),
        "{result:?}"
    );
}

#[test]
fn a_staged_appimage_whose_signature_was_deleted_fails_the_check_at_install() {
    let rig = Rig::new("0.2.6");
    let staged = rig.staged();
    fs::remove_file(staged.path.with_added_extension("minisig")).expect("removed");
    assert!(matches!(
        install_fixture(&rig.updater, &staged),
        Err(UpdateError::Io(_))
    ));
}

#[test]
fn the_marker_describes_both_copies_after_exchange_and_rollback() {
    let rig = Rig::new("0.2.6");
    let installed = install_fixture(&rig.updater, &rig.staged()).unwrap();
    assert!(installed.matches_candidate().unwrap());
    assert!(
        installed
            .matches_backup(&installed.marker.incoming)
            .unwrap()
    );
    let lock = installed.layout.lock().unwrap();
    let verified = installed
        .verify_backup(&lock, |_| Ok(report("0.2.6", 1)))
        .unwrap();
    installed.rollback(&lock, &verified).unwrap();
    assert_eq!(text(&rig.install_path()), "old");
    assert!(marker::read(&installed.layout.marker()).unwrap().is_none());
    assert!(transaction::was_rolled_back(&installed.layout, "0.3.0").unwrap());
}

#[test]
fn restore_refuses_a_modified_backup_or_the_wrong_reported_version() {
    for changed in ["bytes", "inode", "version"] {
        let rig = Rig::new("0.2.6");
        let installed = install_fixture(&rig.updater, &rig.staged()).unwrap();
        let backup = &installed.marker.incoming;
        if changed == "bytes" {
            let modified = fs::metadata(backup).unwrap().modified().unwrap();
            fs::write(backup, "bad").unwrap();
            fs::File::open(backup)
                .unwrap()
                .set_times(fs::FileTimes::new().set_modified(modified))
                .unwrap();
            assert!(
                installed.matches_backup(backup).unwrap(),
                "the digest must detect the change"
            );
        } else if changed == "inode" {
            fs::rename(backup, rig.folder.path().join("moved")).unwrap();
            fs::write(backup, "old").unwrap();
        }
        let lock = installed.layout.lock().unwrap();
        let result = installed.verify_backup(&lock, |_| {
            Ok(report(
                if changed == "version" {
                    "0.2.5"
                } else {
                    "0.2.6"
                },
                1,
            ))
        });
        assert!(result.is_err(), "{changed}");
        assert!(installed.matches_candidate().unwrap(), "{changed}");
        assert!(installed.layout.marker().exists(), "{changed}");
    }
}

#[test]
fn a_format_changing_install_can_finish_after_the_exchange_names_revert() {
    let rig = Rig::new("0.2.6");
    let staged = rig.staged();
    let inspect = |path: &Path| {
        Ok(if path == staged.path {
            report("0.3.0", 2)
        } else {
            report("0.2.6", 1)
        })
    };
    let mut installed = rig
        .updater
        .install_for(&staged, fixture_owner(&rig.updater), true, inspect, || true)
        .unwrap();
    installed
        .exchange(&installed.layout.lock().unwrap())
        .unwrap();
    crate::test_support::change_recorded_device(&mut installed.marker);
    installed
        .layout
        .lock()
        .unwrap()
        .arm(&installed.marker)
        .unwrap();

    assert!(matches!(
        rig.updater
            .finish_install(&installed, Some(false.into()), inspect, || false),
        Err(UpdateError::Cancelled)
    ));
    assert_eq!(text(&rig.install_path()), "old");
    assert!(
        marker::read(&installed.layout.marker())
            .unwrap()
            .unwrap()
            .reopen
    );
    rig.updater
        .finish_install(&installed, Some(false.into()), inspect, || true)
        .unwrap();
    assert!(
        !marker::read(&installed.layout.marker())
            .unwrap()
            .unwrap()
            .reopen
    );
    assert!(installed.matches_candidate().unwrap());
    assert!(installed.matches_backup(&staged.path).unwrap());
}
