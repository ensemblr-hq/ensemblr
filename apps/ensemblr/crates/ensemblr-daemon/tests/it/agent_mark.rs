//! ADR 0237 against a real daemon: a raw client whose environment carries
//! this daemon's agent mark is turned away on `daemon.sock` with
//! `agent_process` and closed on `fleet.sock` without an answer; one marked by
//! another daemon, or not at all, is served. The client is this test binary
//! run again as a child, so its environment is the one the daemon reads, as
//! a script an agent wrote would be.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use std::path::Path;
use std::process::Command;
use std::time::Duration;

use ensemblr_core::fleet::MachineKey;
use ensemblr_core::paths::Places;
use ensemblr_daemon::{Config, Daemon};
use ensemblr_protocol::frame::{read_message, write_message};
use ensemblr_protocol::handshake::{Hello, HelloReply};
use ensemblr_protocol::{TunnelRequest, tunnel_line};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::UnixStream;
use tokio::time::timeout;

/// The socket the child dials.
const DIAL: &str = "AGENT_MARK_TEST_DIAL";

/// `daemon` or `fleet`: which protocol the child speaks.
const KIND: &str = "AGENT_MARK_TEST_KIND";

/// What the child prints before its outcome.
const OUTCOME: &str = "outcome=";

/// The mark's variable, as the daemon names it.
const MARK: &str = "ENSEMBLR_AGENT";

/// How long the child waits for an answer.
const PATIENCE: Duration = Duration::from_secs(20);

/// Dials [`DIAL`] when it is set, as a raw client of the [`KIND`] socket,
/// and prints [`OUTCOME`] and what came back; does nothing otherwise. The
/// tests below run it as a child process.
#[tokio::test]
async fn dial_as_a_child() {
    let Some(socket) = std::env::var_os(DIAL) else {
        return;
    };
    let mut stream = UnixStream::connect(&socket).await.unwrap();
    let outcome = match std::env::var(KIND).unwrap().as_str() {
        "daemon" => hello(&mut stream).await,
        _ => tunnel(&mut stream).await,
    };
    println!("{OUTCOME}{outcome}");
}

/// Says hello on `stream` and names the daemon's answer.
///
/// # Arguments
///
/// * `stream` - A connection to `daemon.sock`.
///
/// # Returns
///
/// `welcome`, `rejected:<reason>` or `closed`.
async fn hello(stream: &mut UnixStream) -> String {
    write_message(stream, &Hello::new("raw-script"))
        .await
        .unwrap();
    match timeout(PATIENCE, read_message::<HelloReply, _>(stream)).await {
        Ok(Ok(Some(HelloReply::Welcome { .. }))) => "welcome".to_owned(),
        Ok(Ok(Some(HelloReply::Rejected { reason, .. }))) => format!("rejected:{reason}"),
        _ => "closed".to_owned(),
    }
}

/// Sends a tunnel request on `stream` and says whether any answer came.
///
/// # Arguments
///
/// * `stream` - A connection to `fleet.sock`.
///
/// # Returns
///
/// `answered` or `closed`.
async fn tunnel(stream: &mut UnixStream) -> String {
    let request = TunnelRequest::new(MachineKey([7; 32]), Vec::new(), Vec::new());
    let sent = stream.write_all(&tunnel_line(&request).unwrap()).await;
    let mut answer = Vec::new();
    let read = timeout(PATIENCE, stream.read_to_end(&mut answer)).await;
    if sent.is_ok() && matches!(read, Ok(Ok(_))) && !answer.is_empty() {
        "answered".to_owned()
    } else {
        "closed".to_owned()
    }
}

/// Runs [`dial_as_a_child`] in a child process against `socket`, speaking
/// `kind`, with `mark` as its only `ENSEMBLR_*` variable.
///
/// # Arguments
///
/// * `socket` - The socket to dial.
/// * `kind` - `daemon` or `fleet`.
/// * `mark` - The child's agent mark, or `None` for none.
///
/// # Returns
///
/// What the child printed after [`OUTCOME`].
fn child(socket: &Path, kind: &str, mark: Option<&str>) -> String {
    let mut command = Command::new(std::env::current_exe().unwrap());
    for (name, _) in std::env::vars_os() {
        if name.as_encoded_bytes().starts_with(b"ENSEMBLR_") {
            command.env_remove(name);
        }
    }
    if let Some(mark) = mark {
        command.env(MARK, mark);
    }
    let output = command
        .args(["--exact", "agent_mark::dial_as_a_child", "--nocapture"])
        .env(DIAL, socket)
        .env(KIND, kind)
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    stdout
        .lines()
        .find_map(|line| line.strip_prefix(OUTCOME))
        .unwrap_or_else(|| panic!("the child printed no outcome: {stdout}"))
        .to_owned()
}

/// Starts a daemon in `top` with no Harnesses.
///
/// # Arguments
///
/// * `top` - A scratch folder for its places.
///
/// # Returns
///
/// The daemon and its places.
async fn daemon(top: &Path) -> (Daemon, Places) {
    let places = Places::under(top);
    let daemon = Daemon::start(Config {
        harnesses: false,
        ..Config::new(places.clone()).without_file_watching()
    })
    .await
    .unwrap();
    (daemon, places)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_raw_client_this_daemon_marked_is_turned_away_on_both_sockets() {
    let top = tempfile::tempdir().unwrap();
    let (daemon, places) = daemon(top.path()).await;
    let socket = daemon.socket().to_owned();
    let mark = format!("session:raw@{}", socket.display());

    let main = tokio::task::spawn_blocking({
        let (socket, mark) = (socket.clone(), mark.clone());
        move || child(&socket, "daemon", Some(&mark))
    });
    let fleet = tokio::task::spawn_blocking(move || {
        child(&places.fleet_tunnel_socket(), "fleet", Some(&mark))
    });

    assert_eq!(main.await.unwrap(), "rejected:agent_process");
    assert_eq!(fleet.await.unwrap(), "closed");
    daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_raw_client_another_daemon_marked_or_none_did_is_served() {
    let top = tempfile::tempdir().unwrap();
    let (daemon, places) = daemon(top.path()).await;
    let socket = daemon.socket().to_owned();
    let tunnel = places.fleet_tunnel_socket();

    let outcomes = tokio::task::spawn_blocking(move || {
        let installed = "session:raw@/run/user/1000/ensemblr/daemon.sock";
        [
            child(&socket, "daemon", Some(installed)),
            child(&socket, "daemon", None),
            child(&tunnel, "fleet", Some(installed)),
        ]
    })
    .await
    .unwrap();

    assert_eq!(outcomes, ["welcome", "welcome", "answered"]);
    daemon.shutdown().await;
}
