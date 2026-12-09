//! ADR 0237 from the CLI: `ensemblr` started with the daemon's own agent
//! mark is turned away and says why, so the agent that ran it reads that
//! agents reach Ensemblr through its control tools, and a user in a terminal
//! an agent's process started reads whose mark it carries and how to get a
//! clean shell; with another daemon's
//! mark, or none, it works as the user's own CLI does.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use std::path::Path;
use std::process::{Output, Stdio};
use std::time::Duration;

use ensemblr_core::paths::Places;
use ensemblr_daemon::{Config, Daemon};
use tokio::process::Command;
use tokio::time::timeout;

/// Long enough for a slow machine, short enough that a hang fails the test.
const PATIENCE: Duration = Duration::from_secs(20);

/// The mark's variable, as the daemon names it.
const MARK: &str = "ENSEMBLR_AGENT";

/// Runs `ensemblr --socket <socket> project list` with `mark` as its only
/// `ENSEMBLR_*` variable.
///
/// # Arguments
///
/// * `socket` - The daemon's socket.
/// * `mark` - The process's agent mark, or `None` for none.
///
/// # Returns
///
/// What the CLI printed and how it exited.
async fn list_projects(socket: &Path, mark: Option<&str>) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_ensemblr"));
    for (name, _) in std::env::vars_os() {
        if name.as_encoded_bytes().starts_with(b"ENSEMBLR_") {
            command.env_remove(name);
        }
    }
    if let Some(mark) = mark {
        command.env(MARK, mark);
    }
    command
        .arg("--socket")
        .arg(socket)
        .args(["project", "list"])
        .stdin(Stdio::null())
        .kill_on_drop(true);
    timeout(PATIENCE, command.output()).await.unwrap().unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn the_cli_an_agent_runs_is_refused_and_says_to_use_the_control_tools() {
    let directory = tempfile::tempdir().unwrap();
    let daemon = Daemon::start(Config {
        harnesses: false,
        ..Config::new(Places::under(directory.path()))
    })
    .await
    .unwrap();
    let socket = daemon.socket().to_owned();
    let own = format!("session:cli@{}", socket.display());

    let marked = list_projects(&socket, Some(&own)).await;
    let installed = list_projects(&socket, Some("session:cli@/elsewhere/daemon.sock")).await;
    let user = list_projects(&socket, None).await;

    let said = String::from_utf8_lossy(&marked.stderr);
    assert!(!marked.status.success());
    assert!(
        said.contains("agents reach Ensemblr through its control tools, not its socket"),
        "{said}"
    );
    assert!(
        said.contains("this process was started by Ensemblr Session cli,"),
        "{said}"
    );
    assert!(said.contains("env -u ENSEMBLR_AGENT ensemblr"), "{said}");
    assert!(
        installed.status.success(),
        "{}",
        String::from_utf8_lossy(&installed.stderr)
    );
    assert!(
        user.status.success(),
        "{}",
        String::from_utf8_lossy(&user.stderr)
    );
    daemon.shutdown().await;
}
