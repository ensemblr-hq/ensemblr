//! `ensemblr session open --afk|--plan`: the modes go in `NewSession.modes`,
//! so they hold from the first turn, and the two flags exclude each other.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Command as StdCommand, Output, Stdio};
use std::time::Duration;

use ensemblr_core::paths::Places;
use ensemblr_daemon::{Config, Daemon};
use ensemblr_fake_harness::{FakeConfig, Script};
use serde_json::Value;
use tokio::process::Command;
use tokio::time::{sleep, timeout};

/// Long enough for a slow machine, short enough that a hang fails the test.
const PATIENCE: Duration = Duration::from_secs(60);

/// Git without the user's configuration, and with an identity.
const GIT_ENV: [(&str, &str); 6] = [
    ("GIT_CONFIG_GLOBAL", "/dev/null"),
    ("GIT_CONFIG_NOSYSTEM", "1"),
    ("GIT_AUTHOR_NAME", "Ensemblr Tests"),
    ("GIT_AUTHOR_EMAIL", "tests@ensemblr.invalid"),
    ("GIT_COMMITTER_NAME", "Ensemblr Tests"),
    ("GIT_COMMITTER_EMAIL", "tests@ensemblr.invalid"),
];

/// A fake `gh` that knows only `api user`.
const FAKE_GH: &str =
    "#!/bin/sh\ncase \"$1 $2\" in\n  \"api user\") echo tester ;;\n  *) exit 2 ;;\nesac\n";

/// A turn that tries one write outside the Workspace and waits long for
/// the user's answer, so only AFK's refusal moves it on.
const OUTSIDE_WRITE: &str = r#"{"step":"tool","name":"Edit","input":{"file_path":"/etc/ensemblr-test/x","old_string":"a","new_string":"b"},"result":"ok","permission":{"wait_ms":30000000,"on_timeout":"deny"}}"#;

/// `git -C <directory> <arguments>`.
fn git(directory: &Path, arguments: &[&str]) {
    let output = StdCommand::new("git")
        .arg("-C")
        .arg(directory)
        .args(arguments)
        .envs(GIT_ENV)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "git {arguments:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

/// A repository at `source` with one commit whose remote points nowhere.
fn repository(source: &Path) {
    fs::create_dir_all(source.join(".ensemblr")).unwrap();
    git(source, &["init", "--initial-branch", "main"]);
    fs::write(
        source.join(".ensemblr/settings.toml"),
        "[scripts]\nsetup = \"true\"\n",
    )
    .unwrap();
    git(source, &["add", "."]);
    git(source, &["commit", "--message", "init"]);
    git(
        source,
        &["remote", "add", "origin", "/nonexistent/origin.git"],
    );
    git(source, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
}

/// A daemon on the fake Harness, whose `away` script writes outside.
async fn daemon(directory: &Path) -> Daemon {
    let bin = directory.join("bin");
    fs::create_dir(&bin).unwrap();
    fs::write(bin.join("gh"), FAKE_GH).unwrap();
    fs::set_permissions(bin.join("gh"), fs::Permissions::from_mode(0o755)).unwrap();
    let script = Script::parse(Path::new("away.jsonl"), OUTSIDE_WRITE).unwrap();
    let scripts = BTreeMap::from([("away".to_owned(), script)]);
    let config = Config {
        gh: bin.join("gh"),
        git_env: GIT_ENV
            .iter()
            .map(|(name, value)| (OsString::from(name), OsString::from(value)))
            .collect(),
        harnesses: false,
        fake: Some(FakeConfig {
            rate: 50.0,
            ..FakeConfig::new(scripts)
        }),
        ..Config::new(Places::under(&directory.join("next")))
    };
    Daemon::start(config).await.unwrap()
}

/// Runs `ensemblr --socket <socket> <arguments>`.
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

/// [`ensemblr`] that must exit 0, its standard output as JSON.
async fn json(socket: &Path, arguments: &[&str]) -> Value {
    let output = ensemblr(socket, arguments).await;
    assert_eq!(
        output.status.code(),
        Some(0),
        "ensemblr {arguments:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

/// A daemon with one Project and a Workspace `bach` in it.
async fn world() -> (tempfile::TempDir, Daemon) {
    let directory = tempfile::tempdir().unwrap();
    let source = directory.path().join("src");
    repository(&source);
    let daemon = daemon(directory.path()).await;
    let socket = daemon.socket().to_owned();
    let added = json(
        &socket,
        &["project", "add", source.to_str().unwrap(), "--json"],
    )
    .await;
    let project = added["id"].as_str().unwrap().to_owned();
    json(
        &socket,
        &["workspace", "create", &project, "--name", "bach", "--json"],
    )
    .await;
    (directory, daemon)
}

#[tokio::test(flavor = "multi_thread")]
async fn afk_and_plan_together_exit_2_and_open_nothing() {
    let (_directory, daemon) = world().await;
    let socket = daemon.socket().to_owned();
    let output = ensemblr(&socket, &["session", "open", "bach", "--afk", "--plan"]).await;
    assert_eq!(output.status.code(), Some(2));
    let said = String::from_utf8_lossy(&output.stderr);
    assert!(said.contains("cannot be used with"), "{said}");
    let listed = json(&socket, &["session", "list", "--json"]).await;
    assert_eq!(listed, Value::Array(Vec::new()));
    daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn each_flag_opens_the_session_in_its_mode_and_none_in_neither() {
    let (_directory, daemon) = world().await;
    let socket = daemon.socket().to_owned();
    for (flag, plan, afk) in [
        (Some("--plan"), true, false),
        (Some("--afk"), false, true),
        (None, false, false),
    ] {
        let mut arguments = vec!["session", "open", "bach", "--model", "fake/away", "--json"];
        arguments.extend(flag);
        let opened = json(&socket, &arguments).await;
        assert_eq!(opened["modes"]["plan"], plan, "{flag:?}");
        assert_eq!(opened["modes"]["afk"], afk, "{flag:?}");
    }
    daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn afk_holds_from_the_first_turn() {
    let (_directory, daemon) = world().await;
    let socket = daemon.socket().to_owned();
    let opened = json(
        &socket,
        &[
            "session",
            "open",
            "bach",
            "--afk",
            "--model",
            "fake/away",
            "-m",
            "go",
            "--json",
        ],
    )
    .await;
    let id = opened["id"].as_str().unwrap().to_owned();
    let mut log = String::new();
    for _ in 0..120 {
        let page = json(&socket, &["session", "log", &id, "--json"]).await;
        log = page.to_string();
        if log.contains("ToolRefused") || log.contains("tool_refused") {
            break;
        }
        sleep(Duration::from_millis(250)).await;
    }
    assert!(
        log.to_lowercase().contains("afk") && !log.contains("PermissionAsk"),
        "the outside write was not refused by AFK on the first turn: {log}"
    );
    daemon.shutdown().await;
}
