//! The `ensemblr` binary: usage errors that send nothing, a socket nobody
//! answers on, and `daemon start` and `stop` against a daemon in this
//! process.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use std::path::Path;
use std::process::{Output, Stdio};
use std::time::Duration;

use ensemblr_core::paths::Places;
use ensemblr_daemon::{Config, Daemon};
use tokio::net::UnixListener;
use tokio::process::Command;
use tokio::time::timeout;

/// Long enough for a slow machine, short enough that a hang fails the test.
const PATIENCE: Duration = Duration::from_secs(20);

/// Runs `ensemblr --socket <socket> <arguments>`, stdin closed, without the
/// `ENSEMBLR_*` variables this process inherited.
async fn ensemblr(socket: &Path, arguments: &[&str]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_ensemblr"));
    for (name, _) in std::env::vars_os() {
        if name.as_encoded_bytes().starts_with(b"ENSEMBLR_") {
            command.env_remove(name);
        }
    }
    command
        .arg("--socket")
        .arg(socket)
        .args(arguments)
        .stdin(Stdio::null())
        .kill_on_drop(true);
    timeout(PATIENCE, command.output()).await.unwrap().unwrap()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[tokio::test]
async fn deleting_a_workspace_without_yes_exits_2_and_sends_nothing() {
    let directory = tempfile::tempdir().unwrap();
    let socket = directory.path().join("daemon.sock");
    let listener = UnixListener::bind(&socket).unwrap();

    let output = ensemblr(&socket, &["workspace", "delete", "bach"]).await;

    assert_eq!(output.status.code(), Some(2), "{}", stderr(&output));
    assert!(stderr(&output).contains("--yes"), "{}", stderr(&output));
    // The CLI has exited, so a connection it made would be waiting here.
    let connected = timeout(Duration::from_millis(200), listener.accept()).await;
    assert!(connected.is_err(), "the CLI connected");
}

#[tokio::test]
async fn a_socket_given_that_nobody_answers_on_starts_no_daemon() {
    let directory = tempfile::tempdir().unwrap();
    let socket = directory.path().join("daemon.sock");

    let output = ensemblr(&socket, &["project", "list"]).await;

    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr(&output).starts_with("ensemblr: the Ensemblr daemon isn't running"),
        "{}",
        stderr(&output)
    );
    assert!(!socket.exists());
}

#[tokio::test]
async fn daemon_stop_without_a_daemon_says_so() {
    let directory = tempfile::tempdir().unwrap();

    let output = ensemblr(&directory.path().join("daemon.sock"), &["daemon", "stop"]).await;

    assert!(output.status.success(), "{}", stderr(&output));
    assert!(
        stderr(&output).contains("isn't running"),
        "{}",
        stderr(&output)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn daemon_start_names_the_running_daemon_and_daemon_stop_stops_it() {
    let directory = tempfile::tempdir().unwrap();
    let daemon = Daemon::start(Config {
        harnesses: false,
        ..Config::new(Places::under(directory.path()))
    })
    .await
    .unwrap();
    let socket = daemon.socket().to_owned();

    let started = ensemblr(&socket, &["daemon", "start"]).await;
    assert!(started.status.success(), "{}", stderr(&started));
    assert!(
        stderr(&started).contains(&format!("process {}", std::process::id())),
        "{}",
        stderr(&started)
    );

    // `daemon stop` waits for the socket to go, which `shutdown` does.
    let stopping = tokio::spawn({
        let socket = socket.clone();
        async move { ensemblr(&socket, &["daemon", "stop"]).await }
    });
    timeout(PATIENCE, daemon.stopped()).await.unwrap();
    daemon.shutdown().await;
    let stopped = stopping.await.unwrap();

    assert!(stopped.status.success(), "{}", stderr(&stopped));
    assert!(
        stderr(&stopped).contains("Stopped the daemon."),
        "{}",
        stderr(&stopped)
    );
    assert!(!socket.exists());
}
