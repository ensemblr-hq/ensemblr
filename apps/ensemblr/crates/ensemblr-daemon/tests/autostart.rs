//! A client that finds no socket starts `ensemblr-daemon` itself, which
//! answers on the client's places and stops when asked (phase 4 plan
//! §4.3).
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use ensemblr_client::{Client, ClientError, connect_or_start};
use ensemblr_core::paths::Places;
use rustix::process::{Pid, Signal, kill_process};
use tokio::time::{Instant, sleep, timeout};

/// Long enough for a slow machine, short enough that a hang fails the test.
const PATIENCE: Duration = Duration::from_secs(10);

/// Ends a daemon the test started, should the test fail before it stops
/// it: the daemon has a session of its own and would outlive the test.
struct Running(Option<Pid>);

impl Drop for Running {
    fn drop(&mut self) {
        if let Some(pid) = self.0 {
            let _gone = kill_process(pid, Signal::TERM);
        }
    }
}

/// `ensemblr-daemon` behind a script in `directory` that turns its search
/// for the user's Harnesses off; `exec` keeps the daemon's process id.
fn daemon_program(directory: &Path) -> PathBuf {
    let daemon = Path::new(env!("CARGO_BIN_EXE_ensemblr-daemon"));
    let program = directory.join("ensemblr-daemon");
    let script = format!(
        "#!/bin/sh\nENSEMBLR_NEXT_HARNESSES=0 exec '{}' \"$@\"\n",
        daemon.display()
    );
    fs::write(&program, script).unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    program
}

#[tokio::test(flavor = "multi_thread")]
async fn a_client_that_finds_no_socket_starts_the_daemon_which_answers_and_stops() {
    let directory = tempfile::tempdir().unwrap();
    let places = Places::under(directory.path());
    let program = daemon_program(directory.path());
    let daemon = program.as_path();

    // The client gives a daemon it starts 3 s to answer, which a machine
    // under a whole suite's load can miss; the daemon still comes up.
    let deadline = Instant::now() + PATIENCE;
    let mut connected = connect_or_start(&places, "autostart test", daemon).await;
    while matches!(
        connected,
        Err(ClientError::NotReady { .. } | ClientError::Unreachable { .. })
    ) && Instant::now() < deadline
    {
        sleep(Duration::from_millis(20)).await;
        connected = Client::connect(&places.socket, "autostart test").await;
    }
    let client = connected.unwrap();
    let status = client.status().await.unwrap();
    let mut running = Running(Pid::from_raw(i32::try_from(status.pid).unwrap()));

    assert_ne!(status.pid, std::process::id());
    assert_eq!(status.places, places);
    // A second client finds it, rather than starting another.
    let again = connect_or_start(&places, "autostart test", daemon)
        .await
        .unwrap();
    assert_eq!(again.status().await.unwrap().pid, status.pid);

    timeout(PATIENCE, client.stop()).await.unwrap().unwrap();
    let deadline = Instant::now() + PATIENCE;
    while places.socket.exists() {
        assert!(Instant::now() < deadline, "the socket stayed");
        sleep(Duration::from_millis(20)).await;
    }
    running.0 = None;
    let log = fs::read_to_string(places.log_file()).unwrap();
    assert!(log.contains("listening"), "{log}");
}

/// A daemon that refuses to start leaves its reason in the refusal file,
/// where a client that launchd started it for reads it (ledger 12.3); the
/// next good start removes it.
#[tokio::test(flavor = "multi_thread")]
async fn a_refusing_daemon_leaves_its_reason_and_a_good_start_clears_it() {
    use ensemblr_protocol::start::{StartRefusal, read_refusal};

    let directory = tempfile::tempdir().unwrap();
    let places = Places::under(directory.path());
    let program = daemon_program(directory.path());
    // A plain file where the socket goes: the daemon refuses to start.
    fs::create_dir_all(places.socket.parent().unwrap()).unwrap();
    fs::write(&places.socket, "not a socket").unwrap();
    let environment = ensemblr_core::product::Product::built()
        .channel
        .spec()
        .environment;
    let status = std::process::Command::new(&program)
        .env(environment.root, &places.root)
        .env(environment.config_dir, &places.config_dir)
        .env(environment.data_dir, &places.data_dir)
        .env(environment.socket, &places.socket)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .unwrap();
    assert_eq!(
        status.code(),
        Some(i32::from(StartRefusal::SocketOccupied.code()))
    );
    assert_eq!(
        read_refusal(&places.refusal_file(), None),
        Some(StartRefusal::SocketOccupied)
    );

    fs::remove_file(&places.socket).unwrap();
    let deadline = Instant::now() + PATIENCE;
    let mut connected = connect_or_start(&places, "refusal test", &program).await;
    while matches!(
        connected,
        Err(ClientError::NotReady { .. } | ClientError::Unreachable { .. })
    ) && Instant::now() < deadline
    {
        sleep(Duration::from_millis(20)).await;
        connected = Client::connect(&places.socket, "refusal test").await;
    }
    let client = connected.unwrap();
    let pid = client.status().await.unwrap().pid;
    let mut running = Running(Pid::from_raw(i32::try_from(pid).unwrap()));
    assert!(
        !places.refusal_file().exists(),
        "a good start leaves no refusal behind"
    );
    timeout(PATIENCE, client.stop()).await.unwrap().unwrap();
    running.0 = None;
}
