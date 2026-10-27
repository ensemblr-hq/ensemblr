//! `ensemblr config get|set|path` against a daemon in this process (phase
//! 15, Builder A): a change goes through the daemon's one writer, a value
//! reads back with its source, a refusal prints its English fallback.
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

/// Runs `ensemblr --socket <socket> <arguments>` without the `ENSEMBLR_*`
/// variables this process inherited.
async fn ensemblr(socket: &Path, arguments: &[&str]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_ensemblr"));
    let inherited: Vec<_> = std::env::vars_os()
        .map(|(name, _)| name)
        .filter(|name| name.as_encoded_bytes().starts_with(b"ENSEMBLR_"))
        .collect();
    for name in inherited {
        command.env_remove(name);
    }
    command
        .arg("--socket")
        .arg(socket)
        .args(arguments)
        .stdin(Stdio::null())
        .kill_on_drop(true);
    timeout(PATIENCE, command.output()).await.unwrap().unwrap()
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[tokio::test(flavor = "multi_thread")]
async fn config_set_get_and_path_go_through_the_daemon() {
    let directory = tempfile::tempdir().unwrap();
    let places = Places::under(directory.path());
    let file = places.config_file();
    let daemon = Daemon::start(Config {
        harnesses: false,
        ..Config::new(places)
    })
    .await
    .unwrap();
    let socket = daemon.socket().to_owned();

    let set = ensemblr(&socket, &["config", "set", "app.appearance.theme", "dark"]).await;
    let get = ensemblr(&socket, &["config", "get", "app.appearance.theme"]).await;
    let all = ensemblr(&socket, &["config", "get"]).await;
    let path = ensemblr(&socket, &["config", "path"]).await;
    let bad = ensemblr(
        &socket,
        &["config", "set", "app.appearance.terminalFontSize", "99"],
    )
    .await;
    let unknown = ensemblr(&socket, &["config", "get", "app.nothing"]).await;

    assert!(set.status.success(), "{}", stderr(&set));
    assert_eq!(stdout(&get), "\"dark\"\n");
    assert!(
        stdout(&all).contains("app.appearance.theme = \"dark\"  (config.json)\n"),
        "{}",
        stdout(&all)
    );
    assert_eq!(stdout(&path).trim_end(), file.display().to_string());
    assert_eq!(bad.status.code(), Some(1));
    assert!(
        stderr(&bad).contains("terminalFontSize"),
        "{}",
        stderr(&bad)
    );
    assert_eq!(unknown.status.code(), Some(2), "{}", stderr(&unknown));
    let written: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!(written["app"]["appearance"]["theme"], "dark");
    daemon.shutdown().await;
}
