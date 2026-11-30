//! Fake-host checks for rollback signals and lock-holder changes.

use super::*;

/// Process names in argv do not qualify unrelated executables as candidates.
#[test]
fn only_this_apps_daemon_run_by_this_user_is_the_candidate() {
    let identity = identity();
    let process = |uid, path: &str| Process {
        uid,
        exe: path.into(),
        start: (1, 0),
    };
    assert!(is_candidate(&identity, 501, &process(501, IMAGE)));
    assert!(is_candidate(
        &identity,
        501,
        &process(501, "/tmp/.mount_x/usr/bin/ensemblr-daemon")
    ));
    assert!(!is_candidate(
        &identity,
        501,
        &process(501, "/usr/bin/ensemblr-daemon")
    ));
    assert!(!is_candidate(&identity, 501, &process(0, IMAGE)));
}

/// The `ps` line the launcher asks about `pid`.
fn ps(pid: u32) -> String {
    format!("ps -o uid= -o args= -p {pid}")
}

#[test]
fn a_rollback_stops_the_candidate_a_client_started_then_restarts_and_waits_for_service() {
    let fake = Fake::new()
        .holders(&[&[4242], &[4242], &[], &[], &[4243]])
        .named(&[
            Some((4242, "0.3.1")),
            Some((4242, "0.3.1")),
            Some((4243, "0.3.0")),
        ])
        .printing(&ps(4242), &format!("501 {IMAGE} daemon\n"));
    fake.serving_after.set(Some(3));
    relaunch(Some(unit())).restore(&fake, None).unwrap();
    assert_eq!(*fake.signals.borrow(), [(4242, false)]);
    assert_eq!(
        fake.calls(),
        [
            ps(4242),
            "systemctl --user reset-failed ensemblr-daemon.service".to_owned(),
            "systemctl --user restart ensemblr-daemon.service".to_owned(),
        ]
    );
    assert_eq!(fake.pauses.get(), 3);
}

#[test]
fn a_rollback_stops_the_unit_it_started_before_anything_else() {
    let fake = Fake::new()
        .with_var("INVOCATION_ID", "abc")
        .holders(&[&[], &[4243]])
        .named(&[Some((4243, "0.3.0"))]);
    fake.serving_after.set(Some(0));
    relaunch(None)
        .restore(&fake, Some(Started::Unit("ensemblr-update-x".into())))
        .unwrap();
    assert_eq!(fake.calls()[0], "systemctl --user stop ensemblr-update-x");
}

#[test]
fn a_holder_that_is_neither_candidate_nor_old_is_never_signalled_and_nothing_starts() {
    let fake = Fake::new()
        .holders(&[&[4242]])
        .named(&[Some((4242, "0.2.0"))])
        .printing(&ps(4242), &format!("501 {IMAGE} daemon"));
    let error = relaunch(Some(unit())).restore(&fake, None).unwrap_err();
    assert!(error.to_string().contains("not the update candidate"));
    assert!(fake.signals.borrow().is_empty());
    assert_eq!(fake.count("systemctl"), 0);
}

#[test]
fn a_holder_the_lock_file_does_not_name_is_never_signalled() {
    let unnamed = Fake::new()
        .holders(&[&[4242]])
        .named(&[None])
        .printing(&ps(4242), &format!("501 {IMAGE} daemon"));
    assert!(relaunch(None).restore(&unnamed, None).is_err());
    let other = Fake::new()
        .holders(&[&[4242]])
        .named(&[Some((999, "0.3.1"))])
        .printing(&ps(4242), &format!("501 {IMAGE} daemon"));
    assert!(relaunch(None).restore(&other, None).is_err());
    assert!(unnamed.signals.borrow().is_empty());
    assert!(other.signals.borrow().is_empty());
}

#[test]
fn another_users_daemon_is_never_signalled() {
    let fake = Fake::new()
        .holders(&[&[4242]])
        .named(&[Some((4242, "0.3.1"))])
        .printing(&ps(4242), &format!("0 {IMAGE} daemon"));
    assert!(relaunch(None).restore(&fake, None).is_err());
    assert!(fake.signals.borrow().is_empty());
}

#[test]
fn a_holder_whose_command_cannot_be_checked_is_never_signalled() {
    let fake = Fake::new()
        .holders(&[&[4242]])
        .named(&[Some((4242, "0.3.1"))])
        .failing("ps ");
    assert!(relaunch(None).restore(&fake, None).is_err());
    assert!(fake.signals.borrow().is_empty());
}

#[test]
fn a_candidate_that_ignores_sigterm_is_killed_and_a_survivor_fails_the_restore() {
    let fake = Fake::new()
        .holders(&[&[4242]])
        .named(&[Some((4242, "0.3.1"))])
        .printing(&ps(4242), &format!("501 {IMAGE} daemon"));
    assert!(relaunch(None).restore(&fake, None).is_err());
    assert_eq!(*fake.signals.borrow(), [(4242, false), (4242, true)]);
}

#[test]
fn the_kill_is_skipped_when_the_holder_stopped_being_the_candidate_after_the_term() {
    let fake = Fake::new()
        .with_var("INVOCATION_ID", "abc")
        .holders(&[&[4242]])
        .named(&[
            Some((4242, "0.3.1")),
            Some((4242, "0.3.1")),
            Some((4242, "0.3.0")),
        ])
        .printing(&ps(4242), &format!("501 {IMAGE} daemon"));
    fake.serving_after.set(Some(0));
    relaunch(None).restore(&fake, None).unwrap();
    assert_eq!(*fake.signals.borrow(), [(4242, false)]);
}

#[test]
fn the_old_daemon_already_holding_the_lock_is_left_alone() {
    let fake = Fake::new()
        .holders(&[&[4243]])
        .named(&[Some((4243, "0.3.0"))]);
    fake.serving_after.set(Some(0));
    relaunch(Some(unit())).restore(&fake, None).unwrap();
    assert!(fake.signals.borrow().is_empty());
}
