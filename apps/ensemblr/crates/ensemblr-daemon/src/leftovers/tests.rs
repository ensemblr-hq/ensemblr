use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::process::Command;
use std::thread;

use ensemblr_core::automation::interval::Cause;
use ensemblr_core::{AutomationName, AutomationRunId, ProjectId};
use ensemblr_harness::leftovers::{Graces, Probe};
use ensemblr_protocol::{AutomationRunView, RunOutcome};
use rustix::process::Signal;

use super::{automations_left, ledger, record_run, retry_with, unknown_left};
use crate::automation::store;
use crate::control::ops::workspace::tests::open_harnessless as open;
use crate::shared::Shared;

/// A system that says nothing about any process.
const UNREADABLE: Probe = Probe {
    start_time: |_| None,
    is_gone: |_| false,
    ..Probe::SYSTEM
};

fn rows(shared: &Shared) -> i64 {
    shared
        .state
        .store()
        .read(|sql| Ok(sql.query_row("SELECT COUNT(*) FROM process_groups", [], |row| row.get(0))?))
        .unwrap()
}

#[tokio::test]
async fn a_group_a_dead_daemon_left_is_stopped_at_the_next_start_and_its_row_goes() {
    let top = tempfile::tempdir().unwrap();
    let mut child = sleeper();
    let group = child.id();
    let first = open(top.path());
    // A daemon that dies never drops its entries.
    std::mem::forget(ledger(&first).started(group));
    assert_eq!(rows(&first), 1);
    first.close();
    drop(first);
    // As init reaps the orphans of a dead daemon.
    let ended = thread::spawn(move || child.wait().unwrap());

    let next = open(top.path());

    assert_eq!(ended.join().unwrap().signal(), Some(Signal::TERM.as_raw()));
    assert_eq!(rows(&next), 0);
    next.close();
}

#[tokio::test]
async fn a_groups_row_goes_when_its_entry_does() {
    let top = tempfile::tempdir().unwrap();
    let mut child = sleeper();
    let shared = open(top.path());

    let entry = ledger(&shared).started(child.id());
    assert_eq!(rows(&shared), 1);
    drop(entry);

    assert_eq!(rows(&shared), 0);
    child.kill().unwrap();
    child.wait().unwrap();
    shared.close();
}

/// Records a run of `project` that was running when its daemon died, and that
/// the next one closed.
fn stale_run(shared: &Shared, project: ProjectId) -> AutomationRunId {
    let run = AutomationRunView {
        id: AutomationRunId::from_uuid(uuid::Uuid::now_v7()),
        automation: AutomationName::new("nightly").unwrap(),
        cause: Cause::Interval,
        outcome: RunOutcome::Queued,
        queued_at: 1,
        started_at: None,
        ended_at: None,
        exit_code: None,
        reason: None,
        pickup: None,
    };
    let mut store = shared.state.store();
    store::record_run(&mut store, project, &run, 1, None).unwrap();
    store::cancel_stale(&mut store, 2).unwrap();
    run.id
}

#[tokio::test]
async fn a_run_whose_group_nobody_can_judge_stays_open_until_a_later_try_settles_it() {
    let top = tempfile::tempdir().unwrap();
    let shared = open(top.path());
    let project = ProjectId::from_uuid(uuid::Uuid::from_u128(4));
    let mut child = sleeper();
    let run = stale_run(&shared, project);
    std::mem::forget(record_run(&shared, child.id(), run).unwrap());
    assert!(retry_with(&shared, Graces::SWEEP, &UNREADABLE));

    assert!(automations_left(&shared));
    let holding = store::active(&shared.state.store(), project).unwrap();
    assert_eq!(holding.map(|(_, held)| held), Some(run));
    assert_eq!(child.try_wait().unwrap(), None);

    let ended = thread::spawn(move || child.wait().unwrap());
    assert!(!retry_with(&shared, Graces::SWEEP, &Probe::SYSTEM));

    assert_eq!(ended.join().unwrap().signal(), Some(Signal::TERM.as_raw()));
    assert_eq!(store::active(&shared.state.store(), project).unwrap(), None);
    shared.close();
}

/// A process in a group of its own that runs until it is stopped.
fn sleeper() -> std::process::Child {
    Command::new("sleep")
        .arg("600")
        .process_group(0)
        .spawn()
        .unwrap()
}

/// The child isn't reaped until the end, so its group is still there after the
/// sweep's `SIGKILL`.
#[tokio::test]
async fn a_group_the_release_before_left_counts_as_a_run_over_restarts_until_it_is_settled() {
    let top = tempfile::tempdir().unwrap();
    let mut left = sleeper();
    let first = open(top.path());
    std::mem::forget(ledger(&first).started(left.id()));
    assert!(
        !automations_left(&first),
        "its own jobs are nobody's leftovers"
    );
    first.close();
    drop(first);
    for _ in 0..2 {
        let next = open(top.path());
        assert_eq!(rows(&next), 1);
        assert!(automations_left(&next));
        assert!(unknown_left(&next));
        next.close();
    }

    let shared = open(top.path());
    let mut job = sleeper();
    let entry = ledger(&shared).started(job.id());
    assert!(retry_with(&shared, Graces::SWEEP, &UNREADABLE));
    left.wait().unwrap();
    assert!(!retry_with(&shared, Graces::SWEEP, &Probe::SYSTEM));

    assert!(!unknown_left(&shared));
    assert_eq!(rows(&shared), 1);
    assert_eq!(
        job.try_wait().unwrap(),
        None,
        "a job of this daemon goes on"
    );
    drop(entry);
    job.kill().unwrap();
    job.wait().unwrap();
    shared.close();
}

#[tokio::test]
async fn a_pruned_run_with_a_leftover_group_holds_every_repository() {
    let top = tempfile::tempdir().unwrap();
    let shared = open(top.path());
    shared.state.store().local(|sql| {
        sql.execute("INSERT INTO process_groups (grp, started, boot) VALUES (2147483000, '0', 'unrelated-boot')", [])?;
        sql.execute("INSERT INTO automation_groups (grp, started, run) VALUES (2147483000, '0', '0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d01')", [])?;
        Ok(())
    }).unwrap();
    assert!(unknown_left(&shared));
    assert!(super::automations_left_for(&shared, &[]));
    shared.close();
}
