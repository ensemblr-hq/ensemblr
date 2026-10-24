//! A daemon started by a client that runs where Ensemblr 0.2's variables
//! are set leaks none of them to what it starts (phase 4 plan §6.1 #14):
//! no `ENSEMBLR_CONTROL_*` reaches `gh` or the setup script, which get the
//! Workspace's own `ENSEMBLR_ROOT_PATH` and `ENSEMBLR_PORT` instead.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use ensemblr_client::{NewWorkspace, SetupState, SourceRequest, connect_or_start, places};
use ensemblr_core::paths::Places;
use rustix::process::{Pid, Signal, kill_process};
use tokio::time::{Instant, sleep, timeout};

/// Long enough for a slow machine, short enough that a hang fails the test.
const PATIENCE: Duration = Duration::from_secs(30);

/// The test's directory, for the client it runs in a process of its own.
const DIRECTORY: &str = "END_TO_END_DIRECTORY";

/// Git without the user's configuration, and with an identity.
const GIT_ENV: [(&str, &str); 6] = [
    ("GIT_CONFIG_GLOBAL", "/dev/null"),
    ("GIT_CONFIG_NOSYSTEM", "1"),
    ("GIT_AUTHOR_NAME", "Ensemblr Tests"),
    ("GIT_AUTHOR_EMAIL", "tests@ensemblr.invalid"),
    ("GIT_COMMITTER_NAME", "Ensemblr Tests"),
    ("GIT_COMMITTER_EMAIL", "tests@ensemblr.invalid"),
];

/// A fake `gh` that records its environment and knows only `api user`.
const FAKE_GH: &str = r#"#!/bin/sh
env > "$FAKE_GH_ENV"
case "$1 $2" in
  "api user") echo tester ;;
  *) exit 2 ;;
esac
"#;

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

fn git(directory: &Path, arguments: &[&str]) {
    let mut command = Command::new("git");
    for (name, _) in std::env::vars_os() {
        if name.as_encoded_bytes().starts_with(b"ENSEMBLR_") {
            command.env_remove(name);
        }
    }
    let status = command
        .arg("-C")
        .arg(directory)
        .args(arguments)
        .envs(GIT_ENV)
        .status()
        .unwrap();
    assert!(status.success(), "git {arguments:?}");
}

/// A bare origin and a clone of it whose settings dump the setup script's
/// environment to `$SETUP_ENV`; the clone's path.
fn repository(directory: &Path) -> PathBuf {
    let clone = directory.join("src");
    git(directory, &["init", "--bare", "-b", "main", "origin.git"]);
    git(directory, &["init", "-b", "main", "src"]);
    fs::create_dir(clone.join(".ensemblr")).unwrap();
    fs::write(
        clone.join(".ensemblr/settings.toml"),
        "[scripts]\nsetup = 'env > \"$SETUP_ENV\"'\n",
    )
    .unwrap();
    git(&clone, &["add", "."]);
    git(&clone, &["commit", "-m", "settings"]);
    let origin = directory.join("origin.git");
    git(
        &clone,
        &["remote", "add", "origin", origin.to_str().unwrap()],
    );
    git(&clone, &["push", "--set-upstream", "origin", "main"]);
    git(&clone, &["remote", "set-head", "origin", "--auto"]);
    // Off `main`, so a Workspace can fork from it.
    git(&clone, &["switch", "-c", "work"]);
    clone
}

/// The value of `name` in an `env` dump.
fn value<'a>(dump: &'a str, name: &str) -> Option<&'a str> {
    dump.lines()
        .find_map(|line| line.strip_prefix(name)?.strip_prefix('='))
}

#[test]
#[ignore = "TSC-316 second pass: needs parts C and D merged"]
fn an_auto_started_daemon_passes_no_ensemblr_0_2_variable_to_what_it_starts() {
    let directory = tempfile::tempdir().unwrap();
    let bin = directory.path().join("bin");
    fs::create_dir(&bin).unwrap();
    fs::write(bin.join("gh"), FAKE_GH).unwrap();
    fs::set_permissions(bin.join("gh"), fs::Permissions::from_mode(0o755)).unwrap();
    repository(directory.path());
    let path = std::env::join_paths(
        std::iter::once(bin).chain(std::env::split_paths(&std::env::var_os("PATH").unwrap())),
    )
    .unwrap();
    let home = std::env::var_os("HOME").unwrap();

    // The client runs in a process of its own, so this test can give it the
    // variables an Ensemblr 0.2 terminal has.
    let status = Command::new(std::env::current_exe().unwrap())
        .args(["the_client_that_starts_the_daemon", "--exact", "--ignored"])
        .env(DIRECTORY, directory.path())
        .env("ENSEMBLR_CONTROL_URL", "http://127.0.0.1:1")
        .env("ENSEMBLR_CONTROL_TOKEN", "x")
        .env("ENSEMBLR_ROOT_PATH", Path::new(&home).join("Ensemblr"))
        .env("ENSEMBLR_NEXT_DIRS", directory.path().join("next"))
        .env("PATH", path)
        .env("FAKE_GH_ENV", directory.path().join("gh.env"))
        .env("SETUP_ENV", directory.path().join("setup.env"))
        .envs(GIT_ENV)
        .status()
        .unwrap();
    assert!(status.success());

    let places = Places::under(&directory.path().join("next"));
    for dump in ["gh.env", "setup.env"] {
        let dump = fs::read_to_string(directory.path().join(dump)).unwrap();
        assert!(
            !dump
                .lines()
                .any(|line| line.starts_with("ENSEMBLR_CONTROL_")),
            "{dump}"
        );
    }
    let setup = fs::read_to_string(directory.path().join("setup.env")).unwrap();
    let root = places.root.display().to_string();
    assert_eq!(value(&setup, "ENSEMBLR_ROOT_PATH"), Some(root.as_str()));
    let port: u16 = value(&setup, "ENSEMBLR_PORT").unwrap().parse().unwrap();
    assert!((41_000..=41_999).contains(&port), "{port}");
}

/// Run by the test above, in a process of its own: starts the daemon,
/// opens the repository and creates a Workspace, waits for its setup
/// script, and stops the daemon.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "run by an_auto_started_daemon_passes_no_ensemblr_0_2_variable_to_what_it_starts"]
async fn the_client_that_starts_the_daemon() {
    let Some(directory) = std::env::var_os(DIRECTORY).map(PathBuf::from) else {
        return;
    };
    let places = places::places().unwrap();
    let daemon = Path::new(env!("CARGO_BIN_EXE_ensemblr-daemon"));
    let client = timeout(
        PATIENCE,
        connect_or_start(&places, "end-to-end test", daemon),
    )
    .await
    .unwrap()
    .unwrap();
    let pid = client.status().await.unwrap().pid;
    let mut running = Running(Pid::from_raw(i32::try_from(pid).unwrap()));

    let project = client.add_project(directory.join("src")).await.unwrap();
    let created = client
        .create_workspace(NewWorkspace {
            project: project.id,
            source: SourceRequest::DefaultBranch,
            base: None,
            name: None,
            prompt: None,
        })
        .await
        .unwrap();
    let deadline = Instant::now() + PATIENCE;
    loop {
        let workspaces = client.list_workspaces(None, false).await.unwrap();
        let setup = workspaces
            .iter()
            .find(|workspace| workspace.id == created.summary.id)
            .map(|workspace| workspace.setup);
        match setup {
            Some(SetupState::Succeeded) => break,
            Some(SetupState::Failed { status }) => panic!("setup failed: {status:?}"),
            _ => {}
        }
        assert!(Instant::now() < deadline, "setup didn't finish: {setup:?}");
        sleep(Duration::from_millis(50)).await;
    }

    client.stop().await.unwrap();
    running.0 = None;
}
