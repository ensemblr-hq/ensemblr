use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use std::thread;

use ensemblr_core::paths::Places;
use rustix::process::Signal;

use super::ledger;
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
