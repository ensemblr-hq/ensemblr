//! Installing, relaunching and recovering signed scratch AppImage files.

use super::*;

#[test]
fn the_swap_refuses_an_installed_copy_that_changed_after_discovery() {
    let rig = Rig::new("0.2.6");
    let staged = rig.staged();
    let installed = rig.install_path();
    let running = marker::identity(&installed).expect("running identity");
    let original = installed.with_extension("original");
    fs::rename(&installed, &original).expect("move the original copy");
    fs::write(&installed, "newer installed copy").expect("replace the installed copy");

    assert!(matches!(
        rig.updater.require_running_copy(Some(running)),
        Err(UpdateError::RunningCopyChanged)
    ));
    assert_eq!(text(&installed), "newer installed copy");
    assert_eq!(text(&original), "old");
    assert!(!rig.updater.layout.marker().exists());
    assert!(staged.path.exists());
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
        rig.updater.begin_install(&forged, Vec::new()),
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
        rig.updater.begin_install(&escaping, Vec::new()),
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
        rig.updater.begin_install(&staged, Vec::new()),
        Err(UpdateError::NothingStaged)
    ));
    assert_eq!(rig.updater.staged().expect("read"), None);
}

#[test]
fn a_staged_appimage_altered_after_download_fails_the_check_at_install() {
    let rig = Rig::new("0.2.6");
    let staged = rig.staged();
    fs::write(&staged.path, "tampered after the download").expect("tampered");
    fs::set_permissions(&staged.path, fs::Permissions::from_mode(0o755)).expect("chmod");
    let result = rig.updater.begin_install(&staged, Vec::new());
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
    let result = rig.updater.begin_install(&staged, Vec::new());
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
        rig.updater.begin_install(&staged, Vec::new()),
        Err(UpdateError::Io(_))
    ));
}

#[test]
fn begin_install_arms_the_marker_and_swaps_nothing_until_commit() {
    let rig = Rig::new("0.2.6");
    let staged = rig.staged();
    let pending = rig
        .updater
        .begin_install(&staged, vec!["true".into()])
        .expect("begun");
    assert_eq!(text(&rig.install_path()), "old");
    let marker = marker::read(&rig.updater.layout.marker())
        .expect("read")
        .expect("armed");
    assert_eq!(marker.id, pending.watchdog_args().id);
    assert_eq!(marker.version, "0.3.0");
    assert!(matches!(
        rig.updater.begin_install(&staged, Vec::new()),
        Err(UpdateError::InstallPending)
    ));
    let _watchdog = acknowledge(&pending);
    let installed = pending.commit().expect("committed");
    assert_eq!(fs::read(rig.install_path()).expect("new copy"), PAYLOAD);
    assert_eq!(text(&installed.backup()), "old");
    assert_eq!(rig.updater.staged().expect("read"), None);
}

#[test]
fn the_new_daemon_confirms_and_the_watchdog_deletes_the_backup() {
    let rig = Rig::new("0.2.6");
    let staged = rig.staged();
    let pending = rig
        .updater
        .begin_install(&staged, Vec::new())
        .expect("begun");
    let watching = pending.watchdog_args().clone();
    let pending = std::cell::Cell::new(Some(pending));
    let new_daemon = rig.updater_at("0.3.0");
    let clock = VirtualClock::new(TICK, |wait| {
        if wait == 1 {
            pending
                .take()
                .expect("armed")
                .commit()
                .expect("acknowledged and committed");
        }
        if wait == 2 {
            assert!(new_daemon.confirm_started().expect("confirmed"));
        }
    });
    assert_eq!(
        watchdog::watch_with(&watching, &clock).expect("watched"),
        Outcome::Confirmed
    );
    assert_eq!(fs::read(rig.install_path()).expect("new copy"), PAYLOAD);
    assert!(!rig.updater.layout.backup().exists());
}

#[test]
fn only_the_installed_version_confirms() {
    let rig = Rig::new("0.2.6");
    let staged = rig.staged();
    let _installed = rig.installed(&staged);
    assert!(!rig.updater.confirm_started().expect("old daemon"));
    assert!(
        marker::read(&rig.updater.layout.marker())
            .expect("read")
            .is_some()
    );
    assert!(
        rig.updater_at("0.3.0")
            .confirm_started()
            .expect("new daemon")
    );
}

#[test]
fn a_new_daemon_that_never_answers_is_rolled_back_and_that_version_is_not_offered_again() {
    let rig = Rig::new("0.2.6");
    let staged = rig.staged();
    let pending = rig
        .updater
        .begin_install(&staged, Vec::new())
        .expect("begun");
    let watching = pending.watchdog_args().clone();
    let _watchdog = acknowledge(&pending);
    let _installed = pending.commit().expect("committed");
    assert_eq!(
        watchdog::watch_with(&watching, &VirtualClock::idle(TICK)).expect("watched"),
        Outcome::RolledBack { restarted: false }
    );
    assert_eq!(text(&rig.install_path()), "old");
    assert!(
        marker::read(&rig.updater.layout.marker())
            .expect("read")
            .is_none()
    );

    let outcome = rig.updater.check(None).expect("checked");
    assert!(
        matches!(&outcome, CheckOutcome::RolledBack { version, .. } if version.to_string() == "0.3.0"),
        "{outcome:?}"
    );
    let offered = Available {
        version: semver::Version::new(0, 3, 0),
        feed: rig.feed_for("0.3.0"),
        etag: None,
    };
    assert!(matches!(
        rig.updater.download(&offered, &mut keep_going),
        Err(UpdateError::RolledBack { .. })
    ));
}

#[test]
fn a_failed_release_stays_blocked_after_a_newer_one_also_rolls_back() {
    let rig = Rig::new("0.2.5");
    let older = "0.2.6";
    let path = "/o/r/releases/download/v0.2.6";
    let artifact = format!("{path}/Ensemblr-0.2.6-x86_64.AppImage");
    let older_feed = format!("{path}/update-linux-x64.json");
    let older_list = list("v0.2.6", &["update-linux-x64.json"]);
    rig.stub
        .route(&older_feed, Reply::ok(rig.feed_for(older).to_json()));
    rig.stub.route(&artifact, Reply::ok(PAYLOAD));
    rig.stub.route(
        &format!("{artifact}.minisig"),
        Reply::ok(OLD_VERSIONS_SIGNATURE),
    );
    rig.stub.route(LIST, Reply::ok(older_list.clone()));
    rig.installed(&rig.staged())
        .roll_back()
        .expect("older rollback");
    rig.stub
        .route(LIST, Reply::ok(list("v0.3.0", &["update-linux-x64.json"])));
    rig.installed(&rig.staged())
        .roll_back()
        .expect("newer rollback");

    rig.stub.route(LIST, Reply::ok(older_list));
    assert!(matches!(
        rig.updater.check(None).expect("checked"),
        CheckOutcome::RolledBack { version, .. } if version == semver::Version::new(0, 2, 6)
    ));
}

#[test]
fn a_caller_that_cannot_wait_rolls_back_at_once() {
    let rig = Rig::new("0.2.6");
    let staged = rig.staged();
    let installed = rig.installed(&staged);
    assert_eq!(
        installed.roll_back().expect("rolled back"),
        Outcome::RolledBack { restarted: false }
    );
    assert_eq!(text(&rig.install_path()), "old");
    assert_eq!(installed.roll_back().expect("again"), Outcome::Superseded);
}

#[test]
fn a_commit_after_the_watchdog_gave_up_swaps_nothing() {
    let rig = Rig::new("0.2.6");
    let staged = rig.staged();
    let pending = rig
        .updater
        .begin_install(&staged, Vec::new())
        .expect("begun");
    let outcome = watchdog::watch_with(pending.watchdog_args(), &VirtualClock::idle(TICK));
    assert_eq!(outcome.expect("watched"), Outcome::Aborted);
    assert!(matches!(
        pending.commit(),
        Err(UpdateError::InstallSuperseded)
    ));
    assert_eq!(text(&rig.install_path()), "old");
}

#[test]
fn an_aborted_install_clears_its_marker_and_swaps_nothing() {
    let rig = Rig::new("0.2.6");
    let staged = rig.staged();
    let pending = rig
        .updater
        .begin_install(&staged, Vec::new())
        .expect("begun");
    let args = pending.watchdog_args().clone();
    pending.abort().expect("aborted");
    assert_eq!(
        watchdog::watch_with(&args, &VirtualClock::idle(TICK)).expect("watched"),
        Outcome::Aborted
    );
    assert!(
        marker::read(&rig.updater.layout.marker())
            .expect("read")
            .is_none()
    );
    assert_eq!(text(&rig.install_path()), "old");
    rig.updater
        .begin_install(&staged, Vec::new())
        .expect("a new install may begin");
}

#[test]
fn start_up_recovery_settles_a_stale_install_by_what_is_on_disk() {
    let rig = Rig::new("0.2.6");
    assert_eq!(
        rig.updater.recover_at(0).expect("recovered"),
        Recovery::Idle
    );
    let staged = rig.staged();
    let _installed = rig.installed(&staged);
    let armed_at = marker::read(&rig.updater.layout.marker())
        .expect("read")
        .expect("armed")
        .armed_at;
    assert_eq!(
        rig.updater.recover_at(armed_at + 10).expect("recovered"),
        Recovery::InFlight
    );
    assert_eq!(
        rig.updater.recover_at(armed_at + 1000).expect("recovered"),
        Recovery::Settled(Outcome::RolledBack { restarted: false })
    );
    assert_eq!(text(&rig.install_path()), "old");
}

#[test]
fn start_up_recovery_confirms_the_stale_install_of_the_running_candidate() {
    let rig = Rig::new("0.2.6");
    let staged = rig.staged();
    let _installed = rig.installed(&staged);
    let armed_at = marker::read(&rig.updater.layout.marker())
        .expect("read")
        .expect("armed")
        .armed_at;
    let new_daemon = rig.updater_at("0.3.0");
    assert_eq!(
        new_daemon.recover_at(armed_at + 1000).expect("recovered"),
        Recovery::Settled(Outcome::Confirmed)
    );
    assert_eq!(fs::read(rig.install_path()).expect("new copy"), PAYLOAD);
    assert!(!rig.updater.layout.backup().exists());
}

#[test]
fn an_unacknowledged_install_times_out_without_swapping() {
    let rig = Rig::new("0.2.6");
    let staged = rig.staged();
    let pending = rig
        .updater
        .begin_install(&staged, Vec::new())
        .expect("armed");
    fs::write(rig.updater.layout.watchdog_ack(), "another-transaction").expect("stale ack");
    let result = pending.commit_with(&VirtualClock::idle(TICK), TICK);
    assert!(matches!(result, Err(UpdateError::WatchdogNotReady)));
    assert_eq!(text(&rig.install_path()), "old");
    assert!(!rig.updater.layout.marker().exists());
}

#[test]
fn a_watchdog_that_exits_after_acknowledging_cannot_authorize_a_swap() {
    let rig = Rig::new("0.2.6");
    let staged = rig.staged();
    let pending = rig
        .updater
        .begin_install(&staged, Vec::new())
        .expect("armed");
    drop(acknowledge(&pending));
    let result = pending.commit_with(&VirtualClock::idle(TICK), TICK);
    assert!(matches!(result, Err(UpdateError::WatchdogNotReady)));
    assert_eq!(text(&rig.install_path()), "old");
    assert!(!rig.updater.layout.marker().exists());
}

#[test]
fn a_candidate_replaced_after_verification_is_not_installed() {
    let rig = Rig::new("0.2.6");
    let staged = rig.staged();
    let pending = rig
        .updater
        .begin_install(&staged, Vec::new())
        .expect("armed");
    fs::rename(&staged.path, staged.path.with_extension("other")).expect("move verified file");
    fs::write(&staged.path, PAYLOAD).expect("replacement with same size");
    let _watchdog = acknowledge(&pending);
    assert!(matches!(pending.commit(), Err(UpdateError::NothingStaged)));
    assert_eq!(text(&rig.install_path()), "old");
}

#[test]
fn cleanup_and_a_new_download_cannot_remove_an_interrupted_installs_old_copy() {
    let rig = Rig::new("0.2.6");
    let staged = rig.staged();
    let _pending = rig
        .updater
        .begin_install(&staged, Vec::new())
        .expect("armed");
    swap::exchange(&rig.install_path(), &staged.path).expect("interrupted after exchange");
    rig.updater.discard_staged().expect("cleanup");
    let offered = rig.available();
    assert!(matches!(
        rig.updater.download(&offered, &mut keep_going),
        Err(UpdateError::InstallPending)
    ));
    assert_eq!(text(&staged.path), "old");
    let marker = marker::read(&rig.updater.layout.marker())
        .expect("read")
        .expect("armed");
    assert_eq!(
        rig.updater
            .recover_at(marker.armed_at + 1000)
            .expect("recovered"),
        Recovery::Settled(Outcome::RolledBack { restarted: false })
    );
    assert_eq!(text(&rig.install_path()), "old");
}

#[test]
fn cleanup_keeps_the_backup_of_a_committed_install() {
    let rig = Rig::new("0.2.6");
    let installed = rig.installed(&rig.staged());
    rig.updater.discard_staged().expect("cleanup");
    assert_eq!(text(&installed.backup()), "old");
}

#[test]
fn quit_records_a_request_for_the_next_daemon_without_swapping() {
    let rig = Rig::new("0.2.6");
    let staged = rig.staged();
    rig.updater.defer_install(&staged).expect("deferred");
    assert_eq!(text(&rig.install_path()), "old");
    assert!(!rig.updater.layout.marker().exists());
    let next = rig.updater_at("0.2.6");
    assert_eq!(
        next.deferred_install().expect("read request"),
        Some(staged.clone())
    );
    let _installed = rig.installed(&staged);
    assert_eq!(next.deferred_install().expect("request settled"), None);
}

#[test]
fn a_matching_live_watchdog_keeps_an_old_marker_in_flight() {
    let rig = Rig::new("0.2.6");
    let pending = rig
        .updater
        .begin_install(&rig.staged(), Vec::new())
        .expect("armed");
    let liveness = acknowledge(&pending);
    let _installed = pending.commit().expect("committed");
    let marker = marker::read(&rig.updater.layout.marker())
        .expect("read")
        .expect("armed");
    assert!(marker.armed_at > 0);
    let started = rig.updater_at("0.3.0");
    assert_eq!(
        started
            .recover_at(marker.armed_at + 1000)
            .expect("watchdog alive"),
        Recovery::InFlight
    );
    drop(liveness);
    assert_eq!(
        started
            .recover_at(marker.armed_at + 1000)
            .expect("watchdog gone"),
        Recovery::Settled(Outcome::Confirmed)
    );
}

#[test]
fn a_symlink_to_an_appimage_survives_install_and_rollback() {
    let mut rig = Rig::new("0.2.6");
    let alias = rig.install_path();
    let target = alias.with_extension("real");
    fs::rename(&alias, &target).expect("original target");
    symlink(&target, &alias).expect("AppImage link");
    rig.updater = rig.updater_at("0.2.6");
    rig.updater.preflight().expect("target is writable");
    let installed = rig.installed(&rig.staged());
    assert!(alias.symlink_metadata().expect("link").is_symlink());
    assert_eq!(fs::read(&target).expect("updated target"), PAYLOAD);
    installed.roll_back().expect("rolled back");
    assert_eq!(text(&alias), "old");
    assert!(alias.symlink_metadata().expect("link").is_symlink());
}

#[test]
fn a_dangling_appimage_alias_chain_resolves_to_its_missing_install_target() {
    let rig = Rig::new("0.2.6");
    let alias = rig.install_path();
    let intermediate = alias.with_extension("current");
    let target = alias.with_extension("target");
    fs::remove_file(&alias).expect("missing installed copy");
    symlink(&target, &intermediate).expect("intermediate link");
    symlink(&intermediate, &alias).expect("launch link");
    let updater = rig.updater_at("0.2.6");
    assert_eq!(
        updater.layout.install_path(),
        fs::canonicalize(rig.folder.path())
            .expect("parent")
            .join(target.file_name().expect("target leaf"))
    );
}

#[cfg(feature = "daemon")]
#[test]
fn cancellation_after_watchdog_readiness_leaves_the_old_install_and_stage() {
    let rig = Rig::new("0.2.6");
    let staged = rig.staged();
    rig.updater.defer_install(&staged).unwrap();
    let pending = rig.updater.begin_install(&staged, Vec::new()).unwrap();
    let _watchdog = acknowledge(&pending);

    assert!(matches!(
        pending.commit_if(|| false),
        Err(UpdateError::Cancelled)
    ));
    assert_eq!(text(&rig.install_path()), "old");
    assert_eq!(rig.updater.staged().unwrap(), Some(staged.clone()));
    assert_eq!(rig.updater.deferred_install().unwrap(), Some(staged));
    assert!(!rig.updater.layout.marker().exists());
}

#[cfg(feature = "daemon")]
#[test]
fn startup_requires_the_installed_candidate_to_confirm_explicitly() {
    let rig = Rig::new("0.2.6");
    let staged = rig.staged();
    let _installed = rig.installed(&staged);
    let candidate = rig.updater_at("0.3.0");

    assert!(rig.updater.other_candidate_installed().unwrap());
    assert!(!candidate.other_candidate_installed().unwrap());
    assert_eq!(candidate.recover_for_daemon().unwrap(), Recovery::InFlight);
    assert!(rig.updater.layout.backup().exists());
    assert!(candidate.confirm_started().unwrap());
    assert!(!rig.updater.layout.backup().exists());
}

#[test]
fn rolling_back_an_install_leaves_the_other_confirmed_install_in_place() {
    let first = Rig::new("0.2.6");
    let second = Rig::new("0.2.6");
    let rolled_back = first.installed(&first.staged());
    let _kept = second.installed(&second.staged());

    assert!(second.updater_at("0.3.0").confirm_started().unwrap());
    assert_eq!(
        rolled_back.roll_back().unwrap(),
        Outcome::RolledBack { restarted: false }
    );

    assert_eq!(text(&first.install_path()), "old");
    assert_eq!(fs::read(second.install_path()).unwrap(), PAYLOAD);
    assert!(matches!(
        first.updater.check(None).unwrap(),
        CheckOutcome::RolledBack { .. }
    ));
}

/// After power loss, a single unconfirmed start is allowed before restoring the backup.
#[cfg(feature = "daemon")]
#[test]
fn a_candidate_without_a_watchdog_gets_one_start() {
    let rig = Rig::new("0.2.6");
    let _installed = rig.installed(&rig.staged());
    let candidate = rig.updater_at("0.3.0");
    assert!(matches!(
        candidate.candidate_attempt().unwrap(),
        super::super::CandidateAttempt::Retry(..)
    ));
    assert!(matches!(
        candidate.candidate_attempt().unwrap(),
        super::super::CandidateAttempt::Relaunch
    ));
    assert_eq!(text(&rig.install_path()), "old");
    assert!(transaction::was_rolled_back(&rig.updater.layout, "0.3.0").unwrap());
}
