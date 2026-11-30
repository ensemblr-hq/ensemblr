//! Launcher tests against a fake host: no real service tool, signal, socket or install.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::fs;
use std::io;
use std::time::Duration;

use super::holder::{self, is_candidate, lock_path};
use super::host::{Host, LockIdentity, Process, parse_lock_identity, parse_lsof, parse_proc_locks};
use super::start::{self, Service, Started, job_runs, unit_in_cgroup};
use super::supervise::Supervisor;
use super::*;

const SOCKET: &str = "/run/ensemblr/daemon.sock";
const IMAGE: &str = "/apps/Ensemblr.AppImage";

/// A host that records every command and signal and answers from a script.
#[derive(Default)]
struct Fake {
    vars: HashMap<String, OsString>,
    outputs: HashMap<String, String>,
    failing: Vec<String>,
    holders: RefCell<Vec<Vec<u32>>>,
    identities: RefCell<Vec<Option<LockIdentity>>>,
    serving_after: Cell<Option<u32>>,
    calls: RefCell<Vec<String>>,
    signals: RefCell<Vec<(u32, bool)>>,
    on_pause: RefCell<Option<Box<dyn FnMut()>>>,
    before_restart: RefCell<Option<Box<dyn FnOnce()>>>,
    pauses: Cell<u32>,
}

impl Fake {
    /// A host that is process 77, owned by user 501.
    fn new() -> Self {
        Self::default()
    }

    /// Sets an environment variable.
    fn with_var(mut self, name: &str, value: &str) -> Self {
        self.vars.insert(name.into(), value.into());
        self
    }

    /// Makes every command starting with `prefix` fail.
    fn failing(mut self, prefix: &str) -> Self {
        self.failing.push(prefix.into());
        self
    }

    /// Answers `line` with `output`.
    fn printing(mut self, line: &str, output: &str) -> Self {
        self.outputs.insert(line.into(), output.into());
        self
    }

    /// Answers lock-holder queries in order, repeating the last answer.
    fn holders(self, answers: &[&[u32]]) -> Self {
        *self.holders.borrow_mut() = answers.iter().map(|answer| answer.to_vec()).collect();
        self
    }

    /// Answers lock-file identity reads in order, repeating the last answer.
    fn named(self, answers: &[Option<(u32, &str)>]) -> Self {
        *self.identities.borrow_mut() = answers
            .iter()
            .map(|answer| {
                answer.map(|(pid, version)| LockIdentity {
                    pid,
                    version: version.into(),
                })
            })
            .collect();
        self
    }

    /// The recorded commands.
    fn calls(&self) -> Vec<String> {
        self.calls.borrow().clone()
    }

    /// How many recorded commands start with `prefix`.
    fn count(&self, prefix: &str) -> usize {
        self.calls()
            .iter()
            .filter(|line| line.starts_with(prefix))
            .count()
    }
}

impl Host for Fake {
    fn run(&self, program: &str, args: &[OsString]) -> io::Result<String> {
        let words: Vec<_> = args.iter().map(|arg| arg.to_string_lossy()).collect();
        let line = format!("{program} {}", words.join(" "));
        self.calls.borrow_mut().push(line.clone());
        if (line.starts_with("systemctl --user restart") || line.starts_with("/bin/launchctl kickstart"))
            && let Some(restart) = self.before_restart.borrow_mut().take()
        {
            restart();
        }
        if self.failing.iter().any(|prefix| line.starts_with(prefix)) {
            return Err(io::Error::new(io::ErrorKind::TimedOut, "manager status unknown"));
        }
        Ok(self.outputs.get(&line).cloned().unwrap_or_default())
    }

    fn var(&self, name: &str) -> Option<OsString> {
        self.vars.get(name).cloned()
    }

    fn pid(&self) -> u32 {
        77
    }

    fn uid(&self) -> u32 {
        501
    }

    fn lock_holders(&self, _lock: &Path) -> io::Result<Vec<u32>> {
        let mut answers = self.holders.borrow_mut();
        Ok(if answers.len() > 1 {
            answers.remove(0)
        } else {
            answers.first().cloned().unwrap_or_default()
        })
    }

    fn lock_identity(&self, _lock: &Path) -> Option<LockIdentity> {
        let mut answers = self.identities.borrow_mut();
        if answers.len() > 1 {
            answers.remove(0)
        } else {
            answers.first().cloned().flatten()
        }
    }

    /// Validates the scripted kernel identity before recording a fake signal.
    fn terminate(&self, pid: u32, force: bool, validate: &dyn Fn(&Process) -> io::Result<bool>) -> io::Result<bool> {
        let Ok(shown) = self.run("ps", &words_for_test(pid)) else {
            return Ok(false);
        };
        let mut fields = shown.split_whitespace();
        let Some(uid) = fields.next().and_then(|field| field.parse().ok()) else {
            return Ok(false);
        };
        let Some(exe) = fields.next() else {
            return Ok(false);
        };
        if !validate(&Process { uid, exe: exe.into(), start: (1, 0) })? {
            return Ok(false);
        }
        self.signals.borrow_mut().push((pid, force));
        Ok(true)
    }

    fn serving(&self, _socket: &Path) -> bool {
        self.serving_after
            .get()
            .is_some_and(|polls| self.pauses.get() >= polls)
    }

    fn pause(&self, _duration: Duration) {
        self.pauses.set(self.pauses.get() + 1);
        if let Some(act) = self.on_pause.borrow_mut().as_mut() {
            act();
        }
    }
}

/// The identity of the Ensemblr AppImage under test.
fn identity() -> Identity {
    Identity {
        app: App::Ensemblr,
        install: PathBuf::from(IMAGE),
        candidate: "0.3.1".into(),
        old: "0.3.0".into(),
    }
}

/// A standalone relaunch of the test AppImage, with a socket and an identity.
fn relaunch(service: Option<Service>) -> Relaunch {
    Relaunch {
        service,
        transaction: None,
        fallback: vec![IMAGE.into(), "daemon".into()],
        env: vec![("ENSEMBLR_SOCKET".into(), SOCKET.into())],
        layout: None,
        socket: Some(PathBuf::from(SOCKET)),
        identity: Some(identity()),
    }
}

/// The packaged systemd unit of Ensemblr's daemon.
fn unit() -> Service {
    Service::Systemd {
        unit: "ensemblr-daemon.service".into(),
    }
}

#[test]
fn a_restored_copy_does_not_wait_for_an_old_watchdog() {
    let dir = tempfile::tempdir().unwrap();
    let installed = dir.path().join("installed");
    let incoming = dir.path().join("candidate");
    fs::write(&installed, "original").unwrap();
    fs::write(&incoming, "candidate").unwrap();
    let layout = Layout::new(dir.path(), &installed).unwrap();
    let marker = marker::Marker::new("0.3.1", &incoming).unwrap();
    marker::arm(&layout.marker(), &marker).unwrap();
    let relaunch = Relaunch {
        layout: Some(layout),
        ..Relaunch::default()
    };
    assert_eq!(relaunch.awaiting_watchdog().unwrap(), None);
}

/// A staging folder with an armed install and a handoff request for it.
fn handoff_fixture() -> (tempfile::TempDir, Relaunch, Handoff, Layout) {
    let dir = tempfile::tempdir().unwrap();
    let installed = dir.path().join("installed");
    fs::write(&installed, "original").unwrap();
    let layout = Layout::new(dir.path(), &installed).unwrap();
    let handoff = Handoff {
        request: dir.path().join("restart-1"),
        id: "1".into(),
    };
    let relaunch = Relaunch {
        layout: Layout::new(dir.path(), &installed),
        ..Relaunch::default()
    };
    (dir, relaunch, handoff, layout)
}

#[test]
fn a_confirmed_candidate_holding_the_lock_prevents_a_fallback_restart() {
    let directory = tempfile::tempdir().unwrap();
    let install = directory.path().join("installed");
    fs::write(&install, "candidate").unwrap();
    let mut launch = relaunch(Some(unit()));
    launch.transaction = Some(Box::new(marker::Marker::new("0.3.1", &install).unwrap()));
    launch.identity.as_mut().unwrap().install = install;
    let host = Fake::new().holders(&[&[42]]).named(&[Some((42, "0.3.1"))]);
    launch.run_with(&host).unwrap();
    assert_eq!(host.calls(), Vec::<String>::new());
}

#[test]
fn a_watchdog_that_never_acknowledged_gets_no_request() {
    let (_dir, relaunch, handoff, _layout) = handoff_fixture();
    let taken = relaunch.hand_to_watchdog(&Fake::new(), &handoff).unwrap();
    assert!(!taken);
    assert!(!handoff.request.exists());
}

#[test]
fn a_watchdog_acknowledges_a_successful_start() {
    let (_dir, relaunch, handoff, layout) = handoff_fixture();
    fs::write(layout.watchdog_ack(), &handoff.id).unwrap();
    let _alive = watchdog::lock_liveness(&layout).unwrap();
    let fake = Fake::new();
    let request = handoff.request.clone();
    *fake.on_pause.borrow_mut() = Some(Box::new(move || {
        if let Ok(receipt) = File::options().write(true).open(&request) {
            fs::remove_file(&request).unwrap();
            receipt.set_len(1).unwrap();
        }
    }));
    assert!(relaunch.hand_to_watchdog(&fake, &handoff).unwrap());
}

#[test]
fn dying_after_claiming_does_not_acknowledge_a_start() {
    let (_dir, relaunch, handoff, layout) = handoff_fixture();
    fs::write(layout.watchdog_ack(), &handoff.id).unwrap();
    let mut alive = Some(watchdog::lock_liveness(&layout).unwrap());
    let fake = Fake::new();
    let request = handoff.request.clone();
    *fake.on_pause.borrow_mut() = Some(Box::new(move || {
        if fs::remove_file(&request).is_ok() {
            drop(alive.take());
        }
    }));
    assert!(!relaunch.hand_to_watchdog(&fake, &handoff).unwrap());
}

#[test]
fn a_request_nobody_takes_is_withdrawn_and_the_caller_starts_itself() {
    let (_dir, relaunch, handoff, layout) = handoff_fixture();
    fs::write(layout.watchdog_ack(), &handoff.id).unwrap();
    let _alive = watchdog::lock_liveness(&layout).unwrap();
    let fake = Fake::new();
    assert!(!relaunch.hand_to_watchdog(&fake, &handoff).unwrap());
    assert!(!handoff.request.exists());
    assert_eq!(fake.pauses.get(), PICKUP_POLLS);
    Supervisor::new(&relaunch, &fake, &handoff.request).tick();
    assert_eq!(fake.calls(), Vec::<String>::new());
}

#[test]
fn a_claimed_launch_can_finish_after_the_pickup_deadline() {
    let (_dir, relaunch, handoff, layout) = handoff_fixture();
    fs::write(layout.watchdog_ack(), &handoff.id).unwrap();
    let _alive = watchdog::lock_liveness(&layout).unwrap();
    let fake = Fake::new();
    let request = handoff.request.clone();
    let mut polls = 0;
    let mut owner: Option<File> = None;
    *fake.on_pause.borrow_mut() = Some(Box::new(move || {
        polls += 1;
        if polls == 1 {
            let file = File::options().write(true).open(&request).unwrap();
            file.try_lock().unwrap();
            fs::remove_file(&request).unwrap();
            owner = Some(file);
        }
        if polls == PICKUP_POLLS + 2 {
            owner.as_ref().unwrap().set_len(1).unwrap();
        }
    }));
    assert!(relaunch.hand_to_watchdog(&fake, &handoff).unwrap());
    assert_eq!(fake.pauses.get(), PICKUP_POLLS + 2);
}

#[test]
fn a_candidate_under_systemd_starts_in_a_unit_of_its_own() {
    let fake = Fake::new().with_var("INVOCATION_ID", "abc");
    let started = relaunch(None).start(&fake, true, 2).unwrap();
    assert!(
        matches!(&started, Started::Unit(name) if name == "ensemblr-update-ensemblr-daemon-77-2")
    );
    assert_eq!(
        fake.calls(),
        [format!(
            "systemd-run --user --collect --quiet --property=Type=exec \
             --unit=ensemblr-update-ensemblr-daemon-77-2 \
             --setenv=ENSEMBLR_SOCKET={SOCKET} --setenv=ENSEMBLR_UPDATE_SUPERVISED=1 -- {IMAGE} daemon"
        )]
    );
}

/// A timed-out restart may still be pending, so no second daemon is started directly.
#[test]
fn a_managed_restart_timeout_never_starts_a_standalone_daemon() {
    for service in [unit(), Service::Launchd { target: "gui/501/app".into() }] {
        let fake = Fake::new()
            .with_var("INVOCATION_ID", "abc")
            .failing("systemctl --user restart")
            .failing("/bin/launchctl kickstart");
        assert!(matches!(relaunch(Some(service)).start(&fake, true, 1).unwrap(), Started::Managed(_)));
        assert_eq!(fake.count("systemd-run"), 0);
    }
}

#[test]
fn a_unit_that_systemd_refuses_is_an_error_not_a_child_that_dies_with_the_watchdog() {
    let fake = Fake::new()
        .with_var("INVOCATION_ID", "abc")
        .failing("systemd-run");
    assert!(relaunch(None).start(&fake, true, 1).is_err());
}

#[test]
fn the_watchdog_waits_for_the_service_and_clears_a_start_rate_failure_first() {
    let fake = Fake::new();
    relaunch(Some(unit())).start(&fake, true, 1).unwrap();
    assert_eq!(
        fake.calls(),
        [
            "systemctl --user reset-failed ensemblr-daemon.service",
            "systemctl --user restart ensemblr-daemon.service"
        ]
    );
}

#[test]
fn the_old_daemon_asks_its_service_without_waiting_for_the_restart_that_ends_it() {
    let fake = Fake::new();
    relaunch(Some(unit())).start(&fake, false, 0).unwrap();
    assert_eq!(
        fake.calls(),
        ["systemctl --user --no-block restart ensemblr-daemon.service"]
    );
}

/// Either manager can wait for the old daemon to exit once the receipt is acknowledged.
#[test]
fn managed_restarts_are_acknowledged_before_the_manager_is_called() {
    for service in [unit(), Service::Launchd { target: "gui/501/app".into() }] {
        let dir = tempfile::tempdir().unwrap();
        let request = dir.path().join("restart");
        let receipt = File::create(&request).unwrap();
        let launch = relaunch(Some(service));
        let fake = Fake::new();
        *fake.before_restart.borrow_mut() = Some(Box::new(move || {
            assert_eq!(receipt.metadata().unwrap().len(), 1);
        }));
        Supervisor::new(&launch, &fake, &request).tick();
        assert_eq!(fake.count("/bin/launchctl kickstart") + fake.count("systemctl --user restart"), 1);
    }
}

#[test]
fn a_failed_reset_still_restarts_the_unit() {
    let fake = Fake::new().failing("systemctl --user reset-failed");
    relaunch(Some(unit())).start(&fake, true, 1).unwrap();
    assert_eq!(fake.count("systemctl --user restart"), 1);
}

#[test]
fn a_launchd_job_is_kicked_by_its_gui_target() {
    let fake = Fake::new();
    let job = Service::Launchd {
        target: "gui/501/dev.ensemblr.app.daemon".into(),
    };
    job.restart(&fake, true).unwrap();
    assert_eq!(
        fake.calls(),
        ["/bin/launchctl kickstart -k gui/501/dev.ensemblr.app.daemon"]
    );
}

#[test]
fn a_launchd_job_belongs_to_this_process_only_when_pid_and_bundle_match() {
    let printed = "\tstate = running\n\tprogram = /Apps/Ensemblr.app/Contents/MacOS/ensemblr-daemon\n\tpid = 77\n";
    let daemon = Path::new("/Apps/Ensemblr.app/Contents/MacOS/ensemblr-daemon");
    assert!(job_runs(printed, 77, daemon));
    assert!(!job_runs(printed, 78, daemon));
    assert!(!job_runs(
        printed,
        77,
        Path::new("/Other.app/Contents/MacOS/ensemblr-daemon")
    ));
    let quoted =
        "\tpid = 77\n\"Executable\" => \"/Apps/Ensemblr.app/Contents/MacOS/ensemblr-daemon\"\n";
    assert!(job_runs(quoted, 77, daemon));
}

#[test]
fn a_launchd_job_that_cannot_be_printed_is_not_ours() {
    let fake = Fake::new().failing("/bin/launchctl print");
    let job = Service::Launchd {
        target: "gui/501/dev.ensemblr.app.daemon".into(),
    };
    assert!(!job.runs_this_process(
        &fake,
        Path::new("/Apps/Ensemblr.app/Contents/MacOS/ensemblr-daemon")
    ));
}

#[test]
fn the_unit_is_found_in_the_cgroup_listing() {
    let text =
        "0::/user.slice/user-1000.slice/user@1000.service/app.slice/ensemblr-daemon.service\n";
    assert!(unit_in_cgroup(text, "ensemblr-daemon.service"));
    assert!(!unit_in_cgroup(text, "concierge-daemon.service"));
}

/// Process names in argv do not qualify unrelated executables as candidates.
#[test]
fn only_this_apps_daemon_run_by_this_user_is_the_candidate() {
    let identity = identity();
    let process = |uid, path: &str| Process { uid, exe: path.into(), start: (1, 0) };
    assert!(is_candidate(&identity, 501, &process(501, IMAGE)));
    assert!(is_candidate(&identity, 501, &process(501, "/tmp/.mount_x/usr/bin/ensemblr-daemon")));
    assert!(!is_candidate(&identity, 501, &process(501, "/usr/bin/ensemblr-daemon")));
    assert!(!is_candidate(&identity, 501, &process(0, IMAGE)));
}

/// Arguments selecting the fake process to inspect.
fn words_for_test(pid: u32) -> Vec<OsString> {
    ["-o", "uid=", "-o", "args=", "-p"].into_iter().map(OsString::from)
        .chain([pid.to_string().into()]).collect()
}

/// The `ps` line the launcher asks about `pid`.
fn ps(pid: u32) -> String {
    format!("ps -o uid= -o args= -p {pid}")
}

#[test]
fn a_rollback_stops_the_candidate_a_client_started_then_restarts_and_waits_for_service() {
    let fake = Fake::new()
        .holders(&[&[4242], &[4242], &[], &[4243]])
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

#[test]
fn a_restored_daemon_that_never_serves_fails_the_rollback() {
    let fake = Fake::new().holders(&[&[]]);
    let error = holder::await_serving(&fake, &identity(), Path::new(SOCKET)).unwrap_err();
    assert!(error.to_string().contains("not serving"));
    assert_eq!(fake.pauses.get(), 100);
}

#[test]
fn a_connection_to_the_candidate_does_not_count_as_the_restored_daemon_serving() {
    let fake = Fake::new()
        .holders(&[&[4242]])
        .named(&[Some((4242, "0.3.1"))]);
    fake.serving_after.set(Some(0));
    assert!(holder::await_serving(&fake, &identity(), Path::new(SOCKET)).is_err());
}

#[test]
fn a_lock_file_names_a_process_and_a_version() {
    let named = parse_lock_identity("4242 0.3.1\n").unwrap();
    assert_eq!((named.pid, named.version.as_str()), (4242, "0.3.1"));
    assert_eq!(parse_lock_identity(""), None);
    assert_eq!(parse_lock_identity("4242\n"), None);
    assert_eq!(parse_lock_identity("x 0.3.1\n"), None);
    assert_eq!(parse_lock_identity("4242 0.3.1 extra\n"), None);
}

/// A worker whose old daemon already asked for the relaunch.
fn asking(dir: &Path) -> PathBuf {
    let request = dir.join("restart-1");
    File::create(&request).unwrap();
    request
}

#[test]
fn a_candidate_that_lost_the_lock_and_exited_is_started_again() {
    let dir = tempfile::tempdir().unwrap();
    let request = asking(dir.path());
    let fake = Fake::new()
        .with_var("INVOCATION_ID", "abc")
        .failing("systemctl --user is-active");
    let relaunch = relaunch(None);
    let mut worker = Supervisor::new(&relaunch, &fake, &request);
    let receipt = File::open(&request).unwrap();
    worker.tick();
    assert_eq!(receipt.metadata().unwrap().len(), 1);
    assert!(!request.exists());
    assert_eq!(fake.count("systemd-run"), 1);
    (0..10).for_each(|_| worker.tick());
    assert_eq!(fake.count("systemd-run"), 2);
    assert!(fake.calls()[2].contains("--unit=ensemblr-update-ensemblr-daemon-77-2"));
}

#[test]
fn a_candidate_that_keeps_running_is_left_alone() {
    let dir = tempfile::tempdir().unwrap();
    let request = asking(dir.path());
    let fake = Fake::new().with_var("INVOCATION_ID", "abc");
    let relaunch = relaunch(None);
    let mut worker = Supervisor::new(&relaunch, &fake, &request);
    (0..60).for_each(|_| worker.tick());
    assert_eq!(fake.count("systemd-run"), 1);
}

#[test]
fn a_service_managed_candidate_is_restarted_after_two_empty_checks() {
    let dir = tempfile::tempdir().unwrap();
    let request = asking(dir.path());
    let fake = Fake::new().holders(&[&[]]).printing(
        "systemctl --user show --property=MainPID --value ensemblr-daemon.service",
        "0",
    );
    let relaunch = relaunch(Some(unit()));
    let mut worker = Supervisor::new(&relaunch, &fake, &request);
    worker.tick();
    (0..10).for_each(|_| worker.tick());
    assert_eq!(fake.count("systemctl --user restart"), 1);
    (0..10).for_each(|_| worker.tick());
    assert_eq!(fake.count("systemctl --user restart"), 2);
}

#[test]
fn a_managed_process_still_starting_before_its_lock_is_left_running() {
    let dir = tempfile::tempdir().unwrap();
    let target = "gui/501/dev.ensemblr.app.daemon";
    for (service, query, reply, restart) in [
        (
            unit(),
            "systemctl --user show --property=MainPID --value ensemblr-daemon.service",
            "4201",
            "systemctl --user restart",
        ),
        (
            Service::Launchd {
                target: target.into(),
            },
            "/bin/launchctl print gui/501/dev.ensemblr.app.daemon",
            "  pid = 4201",
            "/bin/launchctl kickstart",
        ),
    ] {
        let fake = Fake::new().printing(query, reply);
        let relaunch = relaunch(Some(service));
        let request = asking(dir.path());
        let mut worker = Supervisor::new(&relaunch, &fake, &request);
        (0..60).for_each(|_| worker.tick());
        assert_eq!(fake.count(restart), 1);
    }
}

#[test]
fn a_failed_start_is_retried_a_limited_number_of_times() {
    let dir = tempfile::tempdir().unwrap();
    let request = asking(dir.path());
    let fake = Fake::new()
        .with_var("INVOCATION_ID", "abc")
        .failing("systemd-run");
    let relaunch = relaunch(None);
    let mut worker = Supervisor::new(&relaunch, &fake, &request);
    let receipt = File::open(&request).unwrap();
    (0..500).for_each(|_| worker.tick());
    assert_eq!(fake.count("systemd-run"), 10);
    assert_eq!(receipt.metadata().unwrap().len(), 0);
}

#[test]
fn the_reopened_app_gets_a_unit_of_its_own_under_systemd() {
    let fake = Fake::new()
        .with_var("INVOCATION_ID", "abc")
        .with_var("DISPLAY", ":0")
        .with_var("WAYLAND_DISPLAY", "wayland-0");
    let opened =
        start::open_in_unit(&fake, "ensemblr-update-open", &OsString::from(IMAGE), &environment::capture(&fake, App::Ensemblr, Vec::new())).unwrap();
    assert!(opened);
    assert_eq!(
        fake.calls(),
        [format!(
            "systemd-run --user --collect --quiet --property=Type=exec \
             --unit=ensemblr-update-open \
             --setenv=DISPLAY=:0 --setenv=WAYLAND_DISPLAY=wayland-0 -- {IMAGE}"
        )]
    );
}

#[test]
fn outside_systemd_the_reopened_app_needs_no_unit() {
    let fake = Fake::new();
    let opened = start::open_in_unit(&fake, "u", &OsString::from(IMAGE), &[]).unwrap();
    assert!(!opened);
    assert_eq!(fake.calls(), Vec::<String>::new());
}

#[test]
fn the_lock_sits_beside_the_socket() {
    assert_eq!(
        lock_path(Path::new(SOCKET)),
        PathBuf::from("/run/ensemblr/daemon.sock.lock")
    );
}

/// lsof reports only holders with a whole-file write lock; open descriptors do not count.
#[test]
fn lsof_distinguishes_locked_and_merely_open_descriptors() {
    assert_eq!(parse_lsof("p300\nf3\nlW\np12\nf4\nl \np300\nf8\nlW\n"), [300]);
}

/// A process that disappears during validation does not prevent the old daemon starting.
#[test]
fn a_disappearing_holder_does_not_block_restore() {
    let fake = Fake::new()
        .holders(&[&[4242], &[], &[4243]])
        .named(&[None, Some((4243, "0.3.0"))]);
    fake.serving_after.set(Some(0));
    relaunch(Some(unit())).restore(&fake, None).unwrap();
    assert!(fake.signals.borrow().is_empty());
    assert_eq!(fake.count("systemctl --user restart"), 1);
}

#[test]
fn rollback_keeps_a_restored_daemon_that_serves_already() {
    let fake = Fake::new()
        .holders(&[&[4243]])
        .named(&[Some((4243, "0.3.0"))]);
    fake.serving_after.set(Some(0));

    relaunch(Some(unit())).restore(&fake, None).unwrap();

    assert_eq!(fake.calls(), Vec::<String>::new());
    assert!(fake.signals.borrow().is_empty());
}

/// Granted Linux flock entries are matched by device and inode and exclude waiters.
#[test]
fn proc_locks_distinguishes_holders_and_waiters() {
    let locks = "1: FLOCK ADVISORY WRITE 12 08:01:100 0 EOF\n1: -> FLOCK ADVISORY WRITE 13 08:01:100 0 EOF\n2: POSIX ADVISORY WRITE 14 08:01:100 0 EOF\n3: FLOCK ADVISORY WRITE 15 08:01:101 0 EOF\n";
    assert_eq!(parse_proc_locks(locks, (8, 1, 100)), [12]);
}

mod paths;
