use std::sync::{Arc, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use ensemblr_core::SessionId;
use ensemblr_core::paths::Places;
use ensemblr_core::timeline::{EntryKind, TimelineEntry, TimelineSeq};

use super::Daemon;
use crate::config::Config;
use crate::shared::Shared;
use crate::store::TimelineRow;

const ENTRIES: u64 = 300;

fn session() -> SessionId {
    "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d01".parse().unwrap()
}

fn row(seq: u64) -> TimelineRow {
    let entry = TimelineEntry {
        seq: TimelineSeq(seq),
        turn: 1,
        at: 0,
        parent_call: None,
        kind: EntryKind::Text {
            text: format!("entry {seq}"),
            incomplete: false,
        },
    };
    TimelineRow::new(session(), &entry).unwrap()
}

fn config(top: &tempfile::TempDir) -> Config {
    Config {
        harnesses: false,
        ..Config::new(Places::under(&top.path().join("dirs")))
    }
}

/// Starts a daemon and queues [`ENTRIES`] timeline entries it hasn't
/// written yet: the store stays locked for `hold`, from before the first.
async fn daemon_with_entries_waiting(top: &tempfile::TempDir, hold: Duration) -> Daemon {
    let daemon = Daemon::start(config(top)).await.unwrap();
    let (locked, taken) = mpsc::channel();
    let shared = Arc::clone(&daemon.shared);
    thread::spawn(move || {
        let _store = shared.state.store();
        locked.send(()).unwrap();
        thread::sleep(hold);
    });
    taken.recv().unwrap();
    for seq in 1..=ENTRIES {
        crate::sessions::queue_timeline(&daemon.shared, row(seq)).await;
    }
    daemon
}

fn stored(shared: &Shared) -> u64 {
    let count: i64 = shared
        .state
        .store()
        .read(|sql| {
            Ok(sql.query_row(
                "SELECT COUNT(*) FROM timeline WHERE session = ?1",
                [session().to_string()],
                |row| row.get(0),
            )?)
        })
        .unwrap();
    u64::try_from(count).unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_stop_that_runs_out_of_its_close_grace_still_writes_every_waiting_entry() {
    let top = tempfile::tempdir().unwrap();
    let daemon = daemon_with_entries_waiting(&top, Duration::from_millis(400)).await;

    let shared = Arc::clone(&daemon.shared);
    let lost = daemon
        .shutdown_within(Duration::from_millis(50), Duration::from_secs(20))
        .await;
    assert_eq!(lost, 0);
    assert_eq!(stored(&shared), ENTRIES);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_connection_that_never_ends_holds_the_stop_only_for_its_grace() {
    let top = tempfile::tempdir().unwrap();
    let mut daemon = Daemon::start(config(&top)).await.unwrap();
    // As a connection whose client stopped reading with its queue full.
    daemon.acceptor.abort();
    daemon.acceptor = tokio::spawn(std::future::pending());
    let started = Instant::now();

    let lost = daemon
        .shutdown_within(Duration::from_millis(50), Duration::from_secs(5))
        .await;

    assert_eq!(lost, 0);
    assert!(started.elapsed() < super::CONNECTIONS_GRACE + Duration::from_secs(2));
}

/// A timed-out flush reports the loss and keeps both startup locks.
#[tokio::test(flavor = "multi_thread")]
async fn a_store_that_takes_nothing_holds_the_stop_only_for_its_grace_and_counts_the_loss() {
    let top = tempfile::tempdir().unwrap();
    let daemon = daemon_with_entries_waiting(&top, Duration::from_secs(3)).await;
    let started = Instant::now();

    let lost = daemon
        .shutdown_within(Duration::from_millis(50), Duration::from_millis(200))
        .await;

    assert!(started.elapsed() < Duration::from_secs(2));
    assert_eq!(lost, usize::try_from(ENTRIES).unwrap());
    assert!(matches!(
        Daemon::start(config(&top)).await,
        Err(crate::shared::StartError::InUse { .. })
    ));
    let mut alternate = config(&top);
    alternate.places.socket.set_file_name("other.sock");
    assert!(matches!(
        Daemon::start(alternate).await,
        Err(crate::shared::StartError::DataInUse { .. })
    ));
}
