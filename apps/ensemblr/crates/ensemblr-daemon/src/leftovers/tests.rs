use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use std::thread;

use ensemblr_core::automation::interval::Cause;
use ensemblr_core::paths::Places;
use ensemblr_core::{AutomationName, AutomationRunId, ProjectId};
use ensemblr_harness::leftovers::{Graces, Probe};
use ensemblr_protocol::{AutomationRunView, RunOutcome};
use rustix::process::Signal;

use super::{automations_left, ledger, record_run, retry_with};
use crate::automation::store;
use crate::config::Config;
use crate::shared::Shared;

fn open(top: &Path) -> Arc<Shared> {
    Shared::open(Config {
        harnesses: false,
        ..Config::new(Places::under(&top.join("dirs"))).without_file_watching()
    })
    .unwrap()
}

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
    let mut child = Command::new("sleep")
        .arg("600")
        .process_group(0)
        .spawn()
        .unwrap();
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
    let mut child = Command::new("sleep")
        .arg("600")
        .process_group(0)
        .spawn()
        .unwrap();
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
    store::record_run(&mut store, project, &run, 1).unwrap();
    store::cancel_stale(&mut store, 2).unwrap();
    run.id
}

#[tokio::test]
async fn a_run_whose_group_nobody_can_judge_stays_open_until_a_later_try_settles_it() {
    let top = tempfile::tempdir().unwrap();
    let shared = open(top.path());
    let project = ProjectId::from_uuid(uuid::Uuid::from_u128(4));
    let mut child = Command::new("sleep")
        .arg("600")
        .process_group(0)
        .spawn()
        .unwrap();
    let run = stale_run(&shared, project);
    std::mem::forget(record_run(&shared, child.id(), run).unwrap());
    let unreadable = Probe {
        start_time: |_| None,
        is_gone: |_| false,
        ..Probe::SYSTEM
    };

    assert!(retry_with(&shared, Graces::SWEEP, &unreadable));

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
