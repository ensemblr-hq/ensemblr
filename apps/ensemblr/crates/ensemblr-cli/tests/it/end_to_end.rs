//! `ensemblr` end to end (phase 4 plan §6.1 #17): a shallow clone of this
//! repository opened as a Project in a temporary root, and a Workspace
//! created, renamed, archived, restored and deleted through the CLI, with
//! git checked after each step. Never the live checkout: its `.git` is
//! Ensemblr 0.2's (ADR 0106), so the clone's origin points nowhere.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Command as StdCommand, Output, Stdio};
use std::time::Duration;

use ensemblr_core::paths::Places;
use ensemblr_daemon::{Config, Daemon};
use serde_json::Value;
use tokio::process::Command;
use tokio::time::timeout;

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

/// `git -C <directory> <arguments>`'s standard output.
pub(crate) fn git(directory: &Path, arguments: &[&str]) -> String {
    let mut command = StdCommand::new("git");
    for (name, _) in std::env::vars_os() {
        if name.as_encoded_bytes().starts_with(b"ENSEMBLR_") {
            command.env_remove(name);
        }
    }
    let output = command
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
    String::from_utf8(output.stdout).unwrap()
}

/// A shallow clone of this repository at `destination`, whose settings run
/// nothing heavy and whose origin is unreachable.
fn clone_this_repository(destination: &Path) {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let top = git(manifest, &["rev-parse", "--show-toplevel"]);
    let source = format!("file://{}", top.trim());
    let parent = destination.parent().unwrap();
    git(
        parent,
        &[
            "clone",
            "--no-hardlinks",
            "--depth",
            "1",
            &source,
            destination.to_str().unwrap(),
        ],
    );
    git(
        destination,
        &["remote", "set-url", "origin", "/nonexistent/origin.git"],
    );
    // This repository's own setup enters the Nix dev shell. `just mac-check`'s
    // copy has no commit, so its clone is empty and gets the file new.
    fs::create_dir_all(destination.join(".ensemblr")).unwrap();
    fs::write(
        destination.join(".ensemblr/settings.toml"),
        "[scripts]\nsetup = \"true\"\n",
    )
    .unwrap();
    git(destination, &["add", ".ensemblr/settings.toml"]);
    git(destination, &["commit", "--message", "test settings"]);
    let current = git(destination, &["branch", "--show-current"]);
    // A clone of a detached checkout (`just signoff`'s worktree) has no branch.
    let branch = if current.trim().is_empty() {
        git(destination, &["switch", "--create", "main"]);
        "main".to_owned()
    } else {
        current
    };
    let tracking = format!("refs/remotes/origin/{}", branch.trim());
    git(destination, &["update-ref", &tracking, "HEAD"]);
}

/// A daemon in this process on [`config`]'s places under `directory`.
async fn daemon(directory: &Path) -> Daemon {
    Daemon::start(config(directory)).await.unwrap()
}

/// Writes the fake `gh` under `directory` and returns the daemon [`Config`]
/// that uses it, git's test variables and places under `directory`, with no
/// Harness.
pub(crate) fn config(directory: &Path) -> Config {
    let bin = directory.join("bin");
    fs::create_dir(&bin).unwrap();
    fs::write(bin.join("gh"), FAKE_GH).unwrap();
    fs::set_permissions(bin.join("gh"), fs::Permissions::from_mode(0o755)).unwrap();
    Config {
        gh: bin.join("gh"),
        git_env: GIT_ENV
            .iter()
            .map(|(name, value)| (OsString::from(name), OsString::from(value)))
            .collect(),
        harnesses: false,
        ..Config::new(Places::under(&directory.join("next")))
    }
}

/// Runs `ensemblr --socket <socket> <arguments>` and checks how it exits.
async fn ensemblr(socket: &Path, arguments: &[&str], code: i32) -> Output {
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
    let output = timeout(PATIENCE, command.output()).await.unwrap().unwrap();
    assert_eq!(
        output.status.code(),
        Some(code),
        "ensemblr {arguments:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    output
}

/// Its standard output, as JSON.
fn json(output: &Output) -> Value {
    serde_json::from_slice(&output.stdout).unwrap()
}

/// How many worktrees git lists for `repository` besides its own and the
/// automation checkout, which the daemon makes in its own time.
fn worktrees(repository: &Path) -> usize {
    git(repository, &["worktree", "list", "--porcelain"])
        .lines()
        .filter(|line| line.starts_with("worktree ") && !line.contains("/automations/"))
        .count()
        - 1
}

fn has_branch(repository: &Path, branch: &str) -> bool {
    !git(repository, &["branch", "--list", branch])
        .trim()
        .is_empty()
}

fn has_ref(repository: &Path, name: &str) -> bool {
    !git(repository, &["for-each-ref", name]).trim().is_empty()
}

#[tokio::test(flavor = "multi_thread")]
async fn the_cli_takes_a_workspace_through_its_life_in_a_clone_of_this_repository() {
    let directory = tempfile::tempdir().unwrap();
    let source = directory.path().join("src");
    clone_this_repository(&source);
    let daemon = daemon(directory.path()).await;
    let socket = daemon.socket().to_owned();

    let added = ensemblr(
        &socket,
        &["project", "add", source.to_str().unwrap(), "--json"],
        0,
    )
    .await;
    let project = json(&added)["id"].as_str().unwrap().to_owned();
    let listed = ensemblr(&socket, &["project", "list", "--json"], 0).await;
    assert_eq!(json(&listed)[0]["id"], project.as_str());

    let created = ensemblr(
        &socket,
        &["workspace", "create", &project, "--name", "bach", "--json"],
        0,
    )
    .await;
    let workspace = json(&created);
    let id = workspace["id"].as_str().unwrap().to_owned();
    let branch = workspace["branch"].as_str().unwrap().to_owned();
    assert_eq!(branch, "tester/bach");
    assert!(has_branch(&source, &branch));
    assert_eq!(worktrees(&source), 1);

    ensemblr(
        &socket,
        &[
            "workspace",
            "rename",
            "bach",
            "--name",
            "brahms",
            "--branch",
            "tester/brahms",
        ],
        0,
    )
    .await;
    assert!(has_branch(&source, "tester/brahms"));
    assert!(!has_branch(&source, &branch));
    let live = ensemblr(&socket, &["workspace", "list", "--json"], 0).await;
    assert_eq!(json(&live)[0]["name"], "brahms");

    let archived = ensemblr(&socket, &["workspace", "archive", "brahms"], 0).await;
    let said = String::from_utf8_lossy(&archived.stderr);
    assert!(said.contains("Archived brahms; freed "), "{said}");
    assert_eq!(worktrees(&source), 0);
    let archive = format!("refs/ensemblr/archived/{id}");
    assert!(has_ref(&source, &archive));
    let listed = ensemblr(&socket, &["workspace", "list", "--archived", "--json"], 0).await;
    assert_eq!(json(&listed)[0]["id"], id.as_str());

    ensemblr(&socket, &["workspace", "restore", "brahms"], 0).await;
    assert_eq!(worktrees(&source), 1);
    assert!(has_branch(&source, "tester/brahms"));

    // Without --yes nothing is sent, so nothing changes.
    ensemblr(&socket, &["workspace", "delete", "brahms"], 2).await;
    assert_eq!(worktrees(&source), 1);
    ensemblr(&socket, &["workspace", "delete", &id, "--yes"], 0).await;
    assert_eq!(worktrees(&source), 0);
    assert!(!has_branch(&source, "tester/brahms"));
    assert!(!has_ref(&source, &archive));
    let left = ensemblr(&socket, &["workspace", "list", "--json"], 0).await;
    assert_eq!(json(&left), Value::Array(Vec::new()));

    daemon.shutdown().await;
}
