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
use ensemblr_core::product::{Channel, Product, UpdatePolicy};
use ensemblr_daemon::{Config, Daemon};
use tokio::io::AsyncWriteExt as _;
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

/// Runs the CLI at `socket` with `arguments` and sends `input` to its confirmation prompt.
async fn ensemblr_with_input(socket: &Path, arguments: &[&str], input: &[u8]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_ensemblr"));
    command
        .arg("--socket")
        .arg(socket)
        .args(arguments)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    let mut child = command.spawn().unwrap();
    child.stdin.take().unwrap().write_all(input).await.unwrap();
    timeout(PATIENCE, child.wait_with_output())
        .await
        .unwrap()
        .unwrap()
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

/// The CLI previews a suggested root and applies an alternate root only after confirmation.
#[tokio::test(flavor = "multi_thread")]
async fn cutover_previews_the_suggested_root_and_applies_only_the_confirmed_root() {
    let directory = tempfile::tempdir().unwrap();
    let scratch = directory.path().canonicalize().unwrap();
    let home = scratch.join("home");
    let places = Places {
        root: home.join("Ensemblr"),
        config_dir: home.join(".config/ensemblr"),
        data_dir: scratch.join("data"),
        socket: directory.path().join("d.sock"),
    };
    std::fs::create_dir_all(&places.config_dir).unwrap();
    std::fs::write(places.config_file(), "{\"schemaVersion\":1}\n").unwrap();
    let suggested_root = places.root.clone();
    let source_root = home.join("Legacy Root");
    std::fs::create_dir_all(&source_root).unwrap();
    let mut config = Config::new(places);
    config.product = Product {
        channel: Channel::Release,
        update_policy: UpdatePolicy::SelfUpdating,
    };
    config.harnesses = false;
    config.harness_homes.codex = home.join(".codex");
    config.harness_homes.pi = home.join(".pi/agent");
    config.harness_homes.home = home;
    let receipt = config.places.data_dir.join("cutover-applied");
    let daemon = Daemon::start(config).await.unwrap();
    let socket = daemon.socket().to_owned();

    let missing = ensemblr(&socket, &["cutover", "--dry-run"]).await;
    assert_eq!(missing.status.code(), Some(1));
    let instruction = stderr(&missing);
    let suggested = suggested_root.to_str().unwrap();
    assert!(instruction.contains(suggested), "{instruction}");
    assert!(instruction.contains("--root PATH"), "{instruction}");
    assert_eq!(missing.stdout.as_slice(), b"");
    assert!(!suggested_root.exists());

    std::fs::create_dir(&suggested_root).unwrap();
    let preview = ensemblr(&socket, &["cutover", "--dry-run"]).await;
    assert!(preview.status.success(), "{}", stderr(&preview));
    let preview = String::from_utf8(preview.stdout).unwrap();
    assert!(preview.starts_with("Cutover plan "), "{preview}");
    assert!(
        preview.contains(&format!("source_root={suggested};")),
        "{preview}"
    );
    assert!(preview.contains("Projects: 0 adopt"), "{preview}");
    assert!(preview.contains("Board state: not counted"), "{preview}");
    assert!(!receipt.exists());

    let root = source_root.to_str().unwrap();
    let alternate = ensemblr(&socket, &["cutover", "--dry-run", "--root", root]).await;
    assert!(alternate.status.success(), "{}", stderr(&alternate));
    let alternate = String::from_utf8(alternate.stdout).unwrap();
    assert!(
        alternate.contains(&format!("source_root={root};")),
        "{alternate}"
    );
    assert!(!receipt.exists());

    let canceled = ensemblr_with_input(&socket, &["cutover"], b"no\n").await;
    assert!(canceled.status.success(), "{}", stderr(&canceled));
    let prompt = stderr(&canceled);
    assert!(prompt.contains(suggested), "{prompt}");
    assert_eq!(prompt.matches("Type yes").count(), 1, "{prompt}");
    assert!(
        String::from_utf8(canceled.stdout)
            .unwrap()
            .contains("Cutover canceled.")
    );
    assert!(!receipt.exists());

    let applied = ensemblr_with_input(&socket, &["cutover", "--root", root], b"yes\n").await;
    assert!(applied.status.success(), "{}", stderr(&applied));
    let prompt = stderr(&applied);
    assert!(prompt.contains(root), "{prompt}");
    assert_eq!(prompt.matches("Type yes").count(), 1, "{prompt}");
    let applied = String::from_utf8(applied.stdout).unwrap();
    assert!(
        applied.contains(&format!("source_root={root};")),
        "{applied}"
    );
    assert!(
        applied.contains("Adopted 0 Projects, 0 Workspaces and 0 Sessions."),
        "{applied}"
    );
    let receipt: serde_json::Value =
        serde_json::from_slice(&std::fs::read(receipt).unwrap()).unwrap();
    assert_eq!(receipt["root"].as_str(), Some(root));

    daemon.shutdown().await;
}

/// The developer CLI refuses the installed socket before dialing it.
#[tokio::test]
async fn a_developer_cli_refuses_the_installed_socket() {
    use ensemblr_client::places;
    use ensemblr_core::paths::{Env, resolve};
    use ensemblr_core::product::Product;

    let product = Product::built();
    if product.is_release_build() {
        return;
    }
    let directory = tempfile::tempdir().unwrap();
    let home = directory.path().as_os_str().to_owned();
    let installed = resolve(
        &Env {
            home: Some(home.clone()),
            xdg_runtime_dir: Some(home.clone()),
            ..Env::default()
        },
        places::platform(),
        product.channel,
    )
    .unwrap();

    for explicit_socket in [false, true] {
        let mut command = Command::new(env!("CARGO_BIN_EXE_ensemblr"));
        command
            .env_clear()
            .env("HOME", &home)
            .env("XDG_RUNTIME_DIR", &home)
            .kill_on_drop(true);
        if explicit_socket {
            command.arg("--socket").arg(&installed.socket);
        } else {
            command.env("ENSEMBLR_SOCKET", &installed.socket);
        }
        let output = timeout(PATIENCE, command.args(["project", "list"]).output())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(output.status.code(), Some(1));
        assert!(
            stderr(&output).contains("protected place"),
            "{}",
            stderr(&output)
        );
    }
}
