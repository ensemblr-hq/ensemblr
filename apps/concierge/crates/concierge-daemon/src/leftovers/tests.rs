use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::process::{Child, Command};
use std::thread::{self, JoinHandle, sleep};
use std::time::Duration;

use ensemblr_harness::leftovers::{Standing, no_such_process};
use rustix::process::{Signal, getpgrp};

use super::*;

/// Short enough for a test that waits out a grace, long enough for a
/// process to end after a signal on a busy machine.
const TEST_GRACES: Graces = Graces {
    term: Duration::from_millis(400),
    kill: Duration::from_secs(5),
};

/// `program` in a process group of its own, as `claude` runs.
fn in_own_group(program: &str, arguments: &[&str]) -> Child {
    Command::new(program)
        .args(arguments)
        .process_group(0)
        .spawn()
        .unwrap()
}

/// Reaps `child` on a thread, as init does for the orphan of a dead daemon,
/// and returns how it ended. Without it the process stays a zombie, which
/// still counts as running in its group.
fn reap(mut child: Child) -> JoinHandle<std::process::ExitStatus> {
    thread::spawn(move || child.wait().unwrap())
}

/// Leaves the record of `child`'s group on disk, as a daemon that died
/// without removing it would.
fn leave_record(root: &Path, child: &Child) {
    let entry = Ledger::new(root).write(child.id()).unwrap();
    std::mem::forget(entry);
}

fn records(root: &Path) -> usize {
    fs::read_dir(root.join(DIRECTORY)).unwrap().count()
}

#[test]
fn a_record_names_the_group_when_its_leader_started_and_the_boot() {
    let record = Record {
        group: 4242,
        started: "Tue Oct 13 12:51:23 2026".to_owned(),
        boot: "5f0d1c1e".to_owned(),
    };

    let json = serde_json::to_string(&record).unwrap();

    assert_eq!(
        json,
        r#"{"group":4242,"started":"Tue Oct 13 12:51:23 2026","boot":"5f0d1c1e"}"#
    );
    assert_eq!(serde_json::from_str::<Record>(&json).unwrap(), record);
}

#[test]
fn the_ledger_keeps_a_record_while_a_group_runs_and_drops_it_after() {
    let root = tempfile::tempdir().unwrap();
    let mut child = in_own_group("sleep", &["600"]);

    let registration = Ledger::new(root.path()).started(child.id());

    let path = root
        .path()
        .join(DIRECTORY)
        .join(format!("{}.json", child.id()));
    let record: Record = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    assert_eq!(Some(record), Record::of(child.id()));
    drop(registration);
    assert!(!path.exists());
    child.kill().unwrap();
    child.wait().unwrap();
}

#[test]
fn a_group_whose_leader_is_gone_leaves_no_record() {
    let root = tempfile::tempdir().unwrap();
    let mut child = in_own_group("true", &[]);
    let group = child.id();
    child.wait().unwrap();

    let registration = Ledger::new(root.path()).started(group);

    assert!(!root.path().join(DIRECTORY).exists());
    drop(registration);
}

#[test]
fn the_ledgers_directory_is_private() {
    use std::os::unix::fs::PermissionsExt as _;
    let root = tempfile::tempdir().unwrap();
    let mut child = in_own_group("sleep", &["600"]);

    let registration = Ledger::new(root.path()).started(child.id());

    let mode = fs::metadata(root.path().join(DIRECTORY))
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o700);
    drop(registration);
    child.kill().unwrap();
    child.wait().unwrap();
}

#[test]
fn a_leftover_claude_is_stopped_at_startup_and_its_record_goes() {
    let root = tempfile::tempdir().unwrap();
    let child = in_own_group("sleep", &["600"]);
    leave_record(root.path(), &child);
    let ended = reap(child);

    sweep(root.path());

    let status = ended.join().unwrap();
    assert_eq!(status.signal(), Some(Signal::TERM.as_raw()));
    assert_eq!(records(root.path()), 0);
}

#[test]
fn a_leftover_claude_that_ignores_sigterm_is_killed() {
    let root = tempfile::tempdir().unwrap();
    let ready = root.path().join("ready");
    // `exec` keeps the ignored signal: the leader is `sleep` itself.
    let script = format!("trap '' TERM; touch {}; exec sleep 600", ready.display());
    let child = in_own_group("sh", &["-c", &script]);
    // A TERM before the trap is set would end it, and the test with it.
    while !ready.exists() {
        sleep(Duration::from_millis(10));
    }
    leave_record(root.path(), &child);
    let ended = reap(child);

    sweep_with(root.path(), TEST_GRACES, &Probe::SYSTEM);

    let status = ended.join().unwrap();
    assert_eq!(status.signal(), Some(Signal::KILL.as_raw()));
    assert_eq!(records(root.path()), 0);
}

#[test]
fn a_group_whose_leader_is_gone_but_has_members_is_stopped() {
    let root = tempfile::tempdir().unwrap();
    let mut leader = in_own_group("sleep", &["600"]);
    let group = i32::try_from(leader.id()).unwrap();
    // A member that joined the leader's group, and outlives the leader.
    let member = Command::new("sleep")
        .arg("600")
        .process_group(group)
        .spawn()
        .unwrap();
    leave_record(root.path(), &leader);
    leader.kill().unwrap();
    leader.wait().unwrap();
    let ended = reap(member);

    sweep(root.path());

    assert_eq!(ended.join().unwrap().signal(), Some(Signal::TERM.as_raw()));
    assert_eq!(records(root.path()), 0);
}

#[test]
fn a_record_whose_start_time_differs_is_removed_and_nothing_is_killed() {
    let root = tempfile::tempdir().unwrap();
    let mut child = in_own_group("sleep", &["600"]);
    let record = Record {
        group: child.id(),
        started: "Mon Jan  1 00:00:00 1990".to_owned(),
        boot: (Probe::SYSTEM.boot)().unwrap(),
    };
    let directory = root.path().join(DIRECTORY);
    fs::create_dir_all(&directory).unwrap();
    fs::write(
        record_path(&directory, &record),
        serde_json::to_vec(&record).unwrap(),
    )
    .unwrap();

    sweep_with(root.path(), TEST_GRACES, &Probe::SYSTEM);

    assert!(
        child.try_wait().unwrap().is_none(),
        "the process was killed"
    );
    assert_eq!(records(root.path()), 0);
    child.kill().unwrap();
    child.wait().unwrap();
}

#[test]
fn a_record_of_a_process_that_is_gone_is_removed() {
    let root = tempfile::tempdir().unwrap();
    let mut child = in_own_group("sleep", &["600"]);
    leave_record(root.path(), &child);
    child.kill().unwrap();
    child.wait().unwrap();

    sweep_with(root.path(), TEST_GRACES, &Probe::SYSTEM);

    assert_eq!(records(root.path()), 0);
}

#[test]
fn a_record_that_cant_be_read_is_removed_and_the_sweep_goes_on() {
    let root = tempfile::tempdir().unwrap();
    let directory = root.path().join(DIRECTORY);
    fs::create_dir_all(&directory).unwrap();
    fs::write(directory.join("1.json.partial"), "{\"group\":").unwrap();
    fs::write(directory.join("stray"), "x").unwrap();
    let child = in_own_group("sleep", &["600"]);
    leave_record(root.path(), &child);
    let ended = reap(child);

    sweep(root.path());

    assert_eq!(ended.join().unwrap().signal(), Some(Signal::TERM.as_raw()));
    assert_eq!(records(root.path()), 0);
}

#[test]
fn a_record_of_the_daemons_own_group_is_never_signalled() {
    let root = tempfile::tempdir().unwrap();
    let own = u32::try_from(getpgrp().as_raw_nonzero().get()).unwrap();
    let directory = root.path().join(DIRECTORY);
    fs::create_dir_all(&directory).unwrap();
    let record = Record {
        group: own,
        started: (Probe::SYSTEM.start_time)(own).unwrap_or_default(),
        boot: (Probe::SYSTEM.boot)().unwrap(),
    };
    fs::write(
        record_path(&directory, &record),
        serde_json::to_vec(&record).unwrap(),
    )
    .unwrap();

    sweep_with(root.path(), TEST_GRACES, &Probe::SYSTEM);

    assert_eq!(records(root.path()), 0);
}

#[test]
fn sweeping_without_a_ledger_directory_does_nothing() {
    let root = tempfile::tempdir().unwrap();

    sweep(root.path());

    assert_eq!(fs::read_dir(root.path()).unwrap().count(), 0);
}

/// A process that reads as running, whatever the system says about it.
const UNREADABLE: Probe = Probe {
    boot: Probe::SYSTEM.boot,
    start_time: |_| None,
    is_gone: |_| false,
};

/// Writes the record of `child`'s group as it is, with `edit` applied.
fn write_record(root: &Path, child: &Child, edit: impl FnOnce(&mut Record)) {
    let mut record = Record::of(child.id()).unwrap();
    edit(&mut record);
    let directory = root.join(DIRECTORY);
    fs::create_dir_all(&directory).unwrap();
    fs::write(
        record_path(&directory, &record),
        serde_json::to_vec(&record).unwrap(),
    )
    .unwrap();
}

#[test]
fn a_record_from_another_boot_is_removed_and_nothing_is_signalled() {
    let root = tempfile::tempdir().unwrap();
    let mut child = in_own_group("sleep", &["600"]);
    // Same pid, same start time, another boot: some other process's by now.
    write_record(root.path(), &child, |record| {
        record.boot = "another boot".to_owned();
    });

    sweep_with(root.path(), TEST_GRACES, &Probe::SYSTEM);

    assert!(
        child.try_wait().unwrap().is_none(),
        "the process was killed"
    );
    assert_eq!(records(root.path()), 0);
    child.kill().unwrap();
    child.wait().unwrap();
}

#[test]
fn a_leader_the_system_wont_read_is_left_alone_and_its_record_is_kept() {
    let root = tempfile::tempdir().unwrap();
    let mut child = in_own_group("sleep", &["600"]);
    leave_record(root.path(), &child);

    sweep_with(root.path(), TEST_GRACES, &UNREADABLE);

    assert!(
        child.try_wait().unwrap().is_none(),
        "the process was killed"
    );
    assert_eq!(records(root.path()), 1);
    child.kill().unwrap();
    child.wait().unwrap();
}

#[test]
fn a_boot_the_system_wont_name_keeps_every_record_and_signals_nothing() {
    let root = tempfile::tempdir().unwrap();
    let mut child = in_own_group("sleep", &["600"]);
    leave_record(root.path(), &child);
    let no_boot = Probe {
        boot: || None,
        ..Probe::SYSTEM
    };

    sweep_with(root.path(), TEST_GRACES, &no_boot);

    assert!(
        child.try_wait().unwrap().is_none(),
        "the process was killed"
    );
    assert_eq!(records(root.path()), 1);
    child.kill().unwrap();
    child.wait().unwrap();
}

#[test]
fn a_kept_record_is_stopped_at_the_next_start_that_can_read_it() {
    let root = tempfile::tempdir().unwrap();
    let child = in_own_group("sleep", &["600"]);
    leave_record(root.path(), &child);
    let ended = reap(child);
    sweep_with(root.path(), TEST_GRACES, &UNREADABLE);

    sweep_with(root.path(), TEST_GRACES, &Probe::SYSTEM);

    assert_eq!(ended.join().unwrap().signal(), Some(Signal::TERM.as_raw()));
    assert_eq!(records(root.path()), 0);
}

#[test]
fn a_leader_is_gone_only_when_the_system_says_no_such_process() {
    let record = Record {
        group: 4242,
        started: "then".to_owned(),
        boot: "this".to_owned(),
    };
    let reading = |start_time: fn(u32) -> Option<String>, is_gone: fn(u32) -> bool| Probe {
        boot: Probe::SYSTEM.boot,
        start_time,
        is_gone,
    };

    assert_eq!(
        record.standing(&reading(|_| Some("then".to_owned()), |_| false)),
        Standing::Same
    );
    assert_eq!(
        record.standing(&reading(|_| Some("later".to_owned()), |_| false)),
        Standing::Recycled
    );
    assert_eq!(
        record.standing(&reading(|_| None, |_| true)),
        Standing::Gone
    );
    assert_eq!(
        record.standing(&reading(|_| None, |_| false)),
        Standing::Unreadable
    );
}

#[test]
fn only_a_pid_nobody_has_is_no_such_process() {
    let mut child = in_own_group("true", &[]);
    let pid = child.id();
    child.wait().unwrap();

    assert!(no_such_process(pid));
    assert!(!no_such_process(std::process::id()));
}

#[test]
fn a_record_is_on_disk_whole_with_its_boot() {
    let root = tempfile::tempdir().unwrap();
    let mut child = in_own_group("sleep", &["600"]);

    let entry = Ledger::new(root.path()).write(child.id()).unwrap();

    let path = root
        .path()
        .join(DIRECTORY)
        .join(format!("{}.json", child.id()));
    let record: Record = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    assert_eq!(Some(record.boot), (Probe::SYSTEM.boot)());
    assert_eq!(records(root.path()), 1, "a partial file was left behind");
    drop(entry);
    child.kill().unwrap();
    child.wait().unwrap();
}
