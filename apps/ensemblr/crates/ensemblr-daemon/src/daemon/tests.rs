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

/// A malformed Fleet row must fail startup before update confirmation.
#[tokio::test]
async fn a_fleet_load_failure_leaves_the_update_attempt_unconfirmed() {
    let top = tempfile::tempdir().unwrap();
    let config = config(&top);
    let state = crate::state::State::open(&config, None).unwrap();
    state
        .store()
        .local(|sql| {
            sql.execute(
                "INSERT INTO fleet_members (key, member) VALUES ('bad', 'bad')",
                [],
            )?;
            Ok(())
        })
        .unwrap();
    let attempt = std::cell::Cell::new(true);
    let result = Shared::listen_and_confirm(
        &config,
        &state,
        ensemblr_socket::local::SocketLock::take(&config.places.socket).unwrap(),
        || attempt.set(false),
    );
    assert!(matches!(result, Err(crate::StartError::Store { .. })));
    assert!(attempt.get());
    assert!(!config.places.socket.exists());
}

/// Watcher preparation must succeed before startup can confirm the attempt.
#[tokio::test]
async fn a_watcher_initialization_failure_leaves_the_update_attempt_unconfirmed() {
    let top = tempfile::tempdir().unwrap();
    let config = config(&top);
    let state = crate::state::State::open(&config, None).unwrap();
    std::fs::remove_dir_all(&config.places.config_dir).unwrap();
    std::fs::write(&config.places.config_dir, "not a directory").unwrap();
    let attempt = std::cell::Cell::new(true);
    let result = Shared::listen_and_confirm(
        &config,
        &state,
        ensemblr_socket::local::SocketLock::take(&config.places.socket).unwrap(),
        || attempt.set(false),
    );
    assert!(matches!(result, Err(crate::StartError::Directory { .. })));
    assert!(attempt.get());
    assert!(!config.places.socket.exists());
}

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
        ..Config::new(Places::under(&top.path().join("dirs"))).without_file_watching()
    }
}

/// Starts a daemon and queues [`ENTRIES`] timeline entries it hasn't
/// written yet: the store stays locked for `hold`, from before the first.
/// Dropping the sender it returns releases the store sooner.
async fn daemon_with_entries_waiting(
    top: &tempfile::TempDir,
    hold: Duration,
) -> (Daemon, mpsc::Sender<()>) {
    let daemon = Daemon::start(config(top)).await.unwrap();
    let (locked, taken) = mpsc::channel();
    let shared = Arc::clone(&daemon.shared);
    let (release, released) = mpsc::channel::<()>();
    thread::spawn(move || {
        let _store = shared.state.store();
        locked.send(()).unwrap();
        let _ = released.recv_timeout(hold);
    });
    taken.recv().unwrap();
    for seq in 1..=ENTRIES {
        crate::sessions::queue_timeline(&daemon.shared, row(seq)).await;
    }
    (daemon, release)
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
    let (daemon, _release) = daemon_with_entries_waiting(&top, Duration::from_millis(400)).await;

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
    assert!(started.elapsed() < super::CONNECTIONS_GRACE + Duration::from_secs(30));
}

/// A cancelled shutdown leaves both locks with any surviving store owner.
#[tokio::test]
async fn dropping_shutdown_keeps_both_locks_with_the_store() {
    let top = tempfile::tempdir().unwrap();
    let mut daemon = Daemon::start(config(&top)).await.unwrap();
    let held = Arc::clone(&daemon.shared);
    let mut stopping = daemon.stopping.subscribe();
    daemon.acceptor.abort();
    daemon.acceptor = tokio::spawn(std::future::pending());

    let shutdown = tokio::spawn(daemon.shutdown());
    stopping.changed().await.unwrap();
    shutdown.abort();
    assert!(shutdown.await.unwrap_err().is_cancelled());
    assert_locks_held(&top).await;
    crate::fleet::stop(&held, Duration::from_secs(1)).await;
}

/// Unwinding after startup has launched work leaves the locks with that work.
#[tokio::test]
async fn a_startup_panic_keeps_both_locks_with_the_store() {
    let top = tempfile::tempdir().unwrap();
    let config = config(&top);
    let (send, receive) = tokio::sync::oneshot::channel();
    let startup = tokio::task::spawn_blocking(move || {
        let lock = ensemblr_socket::local::SocketLock::take(&config.places.socket).unwrap();
        std::fs::create_dir_all(&config.places.data_dir).unwrap();
        let data_lock = ensemblr_socket::local::DataLock::take(&config.places.data_dir).unwrap();
        let (_, stopping) = tokio::sync::watch::channel(false);
        let (shared, _listener) =
            super::open_and_confirm(config, &stopping, (data_lock, lock)).unwrap();
        send.send(Arc::clone(&shared)).unwrap();
        panic!("startup failed after starting the store's work");
    });
    let held = receive.await.unwrap();
    assert!(startup.await.unwrap_err().is_panic());
    assert_locks_held(&top).await;
    tokio::task::spawn_blocking(move || held.close())
        .await
        .unwrap();
}

/// A timed-out flush reports the loss and keeps both startup locks.
#[tokio::test(flavor = "multi_thread")]
async fn a_store_that_takes_nothing_holds_the_stop_only_for_its_grace_and_counts_the_loss() {
    let top = tempfile::tempdir().unwrap();
    let (daemon, _release) = daemon_with_entries_waiting(&top, Duration::from_secs(120)).await;
    let started = Instant::now();

    let lost = daemon
        .shutdown_within(Duration::from_millis(50), Duration::from_millis(200))
        .await;

    assert!(started.elapsed() < Duration::from_secs(30));
    assert_eq!(lost, usize::try_from(ENTRIES).unwrap());
    assert_locks_held(&top).await;
}

/// Checks that replacements using either the same socket or only the same data are refused.
async fn assert_locks_held(top: &tempfile::TempDir) {
    assert!(matches!(
        Daemon::start(config(top)).await,
        Err(crate::shared::StartError::InUse { .. })
    ));
    let mut alternate = config(top);
    alternate.places.socket.set_file_name("other.sock");
    assert!(matches!(
        Daemon::start(alternate).await,
        Err(crate::shared::StartError::DataInUse { .. })
    ));
}
