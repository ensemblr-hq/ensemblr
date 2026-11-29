//! A daemon started by a client that runs where Ensemblr 0.2's variables
//! are set leaks none of them to what it starts (phase 4 plan §6.1 #14):
//! no `ENSEMBLR_CONTROL_*` reaches `gh` or the setup script, which get the
//! Workspace's own `ENSEMBLR_ROOT_PATH` and `ENSEMBLR_PORT` instead. And a
//! client's subscriptions, through the socket, follow a Workspace's summary
//! and detail until it is deleted.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use ensemblr_client::{
    Client, ClientError, NewWorkspace, SetupState, SourceRequest, WatchState, WorkspaceDetail,
    WorkspaceEvent, WorkspaceSubscription, WorkspacesEvent, WorkspacesSubscription,
    connect_or_start, places,
};
use ensemblr_core::WorkspaceId;
use ensemblr_core::paths::Places;
use ensemblr_daemon::{Config, Daemon};
use rustix::process::{Pid, Signal, kill_process};
use tokio::time::{Instant, sleep, timeout, timeout_at};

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
        .env("ENSEMBLR_DIRS", directory.path().join("next"))
        // The daemon it starts looks for none of the user's Harnesses.
        .env("ENSEMBLR_HARNESSES", "0")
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
    let client = start_daemon(&places).await;
    let pid = client.status().await.unwrap().pid;
    let mut running = Running(Pid::from_raw(i32::try_from(pid).unwrap()));

    let project = client.add_project(directory.join("src")).await.unwrap();
    let created = client
        .create_workspace(NewWorkspace {
            id: None,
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

/// Starts the daemon as a client does and connects to it, within
/// [`PATIENCE`]. The client gives a daemon it starts 3 s to answer, which
/// a machine under a whole suite's load can miss; the daemon still comes up.
async fn start_daemon(places: &Places) -> Client {
    let daemon = Path::new(env!("CARGO_BIN_EXE_ensemblr-daemon"));
    let deadline = Instant::now() + PATIENCE;
    let mut connected = timeout_at(
        deadline,
        connect_or_start(places, "end-to-end test", daemon),
    )
    .await
    .unwrap();
    while matches!(
        connected,
        Err(ClientError::NotReady { .. } | ClientError::Unreachable { .. })
    ) && Instant::now() < deadline
    {
        sleep(Duration::from_millis(50)).await;
        connected = Client::connect(&places.socket, "end-to-end test").await;
    }
    connected.unwrap()
}

/// The next detail `subscription` reports, within [`PATIENCE`].
async fn next_detail(subscription: &mut WorkspaceSubscription) -> WorkspaceDetail {
    match timeout(PATIENCE, subscription.next())
        .await
        .unwrap()
        .unwrap()
    {
        WorkspaceEvent::Changed(detail) => *detail,
        other => panic!("expected a detail, got {other:?}"),
    }
}

/// Waits, within [`PATIENCE`], for the summaries event `wanted` accepts.
async fn wait_for(
    subscription: &mut WorkspacesSubscription,
    wanted: impl Fn(&WorkspacesEvent) -> bool,
) {
    let deadline = Instant::now() + PATIENCE;
    loop {
        let event = timeout_at(deadline, subscription.next())
            .await
            .unwrap()
            .unwrap();
        if wanted(&event) {
            return;
        }
    }
}

fn changed(event: &WorkspacesEvent, workspace: WorkspaceId) -> bool {
    matches!(event, WorkspacesEvent::WorkspaceChanged(summary) if summary.id == workspace)
}

#[tokio::test(flavor = "multi_thread")]
async fn subscriptions_through_the_socket_follow_a_workspace_until_it_is_deleted() {
    let directory = tempfile::tempdir().unwrap();
    let bin = directory.path().join("bin");
    fs::create_dir(&bin).unwrap();
    fs::write(bin.join("gh"), FAKE_GH).unwrap();
    fs::set_permissions(bin.join("gh"), fs::Permissions::from_mode(0o755)).unwrap();
    let source = repository(directory.path());
    let config = Config {
        gh: bin.join("gh"),
        git_env: GIT_ENV
            .iter()
            .map(|(name, value)| (OsString::from(name), OsString::from(value)))
            .collect(),
        harnesses: false,
        ..Config::new(Places::under(&directory.path().join("next")))
    };
    let daemon = Daemon::start(config).await.unwrap();
    let client = Client::connect(daemon.socket(), "subscriptions test")
        .await
        .unwrap();

    let mut summaries = client.subscribe_workspaces().await.unwrap();
    assert_eq!(summaries.workspaces(), []);
    let project = client.add_project(&source).await.unwrap();
    let created = client
        .create_workspace(NewWorkspace {
            id: None,
            project: project.id,
            source: SourceRequest::DefaultBranch,
            base: None,
            name: None,
            prompt: None,
        })
        .await
        .unwrap();
    let id = created.summary.id;
    wait_for(&mut summaries, |event| changed(event, id)).await;

    // The first detail subscriber opens the Workspace's watcher.
    let mut detail = client.subscribe_workspace(id).await.unwrap();
    let mut current = detail.detail().clone();
    while current.watch != WatchState::Watching {
        current = next_detail(&mut detail).await;
    }
    fs::write(current.path.join("new.txt"), "new\n").unwrap();
    while !current.files.iter().any(|file| file.path == "new.txt") {
        current = next_detail(&mut detail).await;
    }
    wait_for(&mut summaries, |event| {
        matches!(event, WorkspacesEvent::WorkspaceChanged(summary)
            if summary.id == id && summary.changes.is_some_and(|changes| changes.files > 0))
    })
    .await;

    client.delete_workspace(id).await.unwrap();
    loop {
        match timeout(PATIENCE, detail.next()).await.unwrap().unwrap() {
            WorkspaceEvent::Removed => break,
            WorkspaceEvent::Changed(_) => {}
            other => panic!("expected the removal, got {other:?}"),
        }
    }
    wait_for(&mut summaries, |event| {
        *event == WorkspacesEvent::WorkspaceRemoved(id)
    })
    .await;

    daemon.shutdown().await;
}

/// Waits for a summary of `workspace` with `files` changed files.
async fn wait_for_files(
    subscription: &mut WorkspacesSubscription,
    workspace: WorkspaceId,
    files: u32,
) {
    wait_for(subscription, |event| {
        matches!(event, WorkspacesEvent::WorkspaceChanged(summary)
            if summary.id == workspace
                && summary.changes.is_some_and(|changes| changes.files == files))
    })
    .await;
}

/// The one worktree under `places`.
fn only_worktree(places: &Places) -> PathBuf {
    let first = |directory: PathBuf| fs::read_dir(directory).unwrap().next().unwrap().unwrap();
    first(first(places.workspaces()).path()).path()
}

/// The sidebar's view: a Workspace nobody has open has each edit in its
/// summary, from its creation and again after the daemon restarts.
#[tokio::test(flavor = "multi_thread")]
async fn a_workspace_nobody_has_open_shows_its_edits_in_its_summary() {
    let directory = tempfile::tempdir().unwrap();
    let bin = directory.path().join("bin");
    fs::create_dir(&bin).unwrap();
    fs::write(bin.join("gh"), FAKE_GH).unwrap();
    fs::set_permissions(bin.join("gh"), fs::Permissions::from_mode(0o755)).unwrap();
    let source = repository(directory.path());
    let config = || Config {
        gh: bin.join("gh"),
        git_env: GIT_ENV
            .iter()
            .map(|(name, value)| (OsString::from(name), OsString::from(value)))
            .collect(),
        harnesses: false,
        ..Config::new(Places::under(&directory.path().join("next")))
    };
    let daemon = Daemon::start(config()).await.unwrap();
    let client = Client::connect(daemon.socket(), "summaries test")
        .await
        .unwrap();
    let mut summaries = client.subscribe_workspaces().await.unwrap();
    let project = client.add_project(&source).await.unwrap();
    let id = client
        .create_workspace(NewWorkspace {
            id: None,
            project: project.id,
            source: SourceRequest::DefaultBranch,
            base: None,
            name: None,
            prompt: None,
        })
        .await
        .unwrap()
        .summary
        .id;
    let worktree = only_worktree(&Places::under(&directory.path().join("next")));
    // Each edit comes after the first stats, so only a watch can see it.
    wait_for_files(&mut summaries, id, 0).await;

    fs::write(worktree.join("one.txt"), "one\n").unwrap();
    wait_for_files(&mut summaries, id, 1).await;
    drop(summaries);
    daemon.shutdown().await;

    let daemon = Daemon::start(config()).await.unwrap();
    let client = Client::connect(daemon.socket(), "summaries test")
        .await
        .unwrap();
    let mut summaries = client.subscribe_workspaces().await.unwrap();
    let worked_out = summaries
        .workspaces()
        .iter()
        .any(|summary| summary.id == id && summary.changes.is_some_and(|c| c.files == 1));
    if !worked_out {
        wait_for_files(&mut summaries, id, 1).await;
    }
    fs::write(worktree.join("two.txt"), "two\n").unwrap();
    wait_for_files(&mut summaries, id, 2).await;
    daemon.shutdown().await;
}

/// The developer daemon starts on its own root and short socket without place overrides.
#[tokio::test]
async fn a_developer_daemon_starts_on_its_checkout_defaults() {
    use ensemblr_core::product::Product;

    if Product::built().is_release_build() {
        return;
    }
    let home = tempfile::tempdir().unwrap();
    let runtime = tempfile::tempdir().unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_ensemblr-daemon"))
        .env_clear()
        .env("HOME", home.path())
        .env("XDG_RUNTIME_DIR", runtime.path())
        .env("TMPDIR", runtime.path())
        .env("ENSEMBLR_HARNESSES", "0")
        .spawn()
        .unwrap();
    let mut running = Running(Pid::from_raw(i32::try_from(child.id()).unwrap()));

    let client = timeout(PATIENCE, async {
        loop {
            assert!(child.try_wait().unwrap().is_none(), "daemon stopped");
            let socket = fs::read_dir(runtime.path())
                .unwrap()
                .flatten()
                .find(|entry| {
                    entry
                        .file_name()
                        .as_encoded_bytes()
                        .starts_with(b"ensemblr-local-")
                })
                .map(|entry| entry.path().join("daemon.sock"));
            if let Some(socket) = socket
                && let Ok(client) = Client::connect(socket, "identity test").await
            {
                break client;
            }
            sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .unwrap();
    let status = client.status().await.unwrap();
    let state = if cfg!(target_os = "macos") {
        home.path().join("Library/Caches/dev.ensemblr.app.local")
    } else {
        home.path().join(".local/state/ensemblr-local")
    };
    assert!(status.places.root.starts_with(&state));
    assert!(status.places.config_dir.starts_with(&state));
    assert!(status.places.data_dir.starts_with(&state));
    assert!(!home.path().join("Ensemblr").exists());
    assert!(!runtime.path().join("ensemblr").exists());
    assert!(status.places.socket.as_os_str().len() <= 103);
    client.stop().await.unwrap();
    let status = child.wait().unwrap();
    running.0 = None;
    assert!(status.success());
}

/// Protected overrides are refused without creating a log or refusal file.
#[tokio::test]
async fn protected_places_are_refused_before_the_daemon_writes() {
    use ensemblr_client::StartRefusal;
    use ensemblr_core::product::Product;

    if Product::built().is_release_build() {
        return;
    }
    let home = tempfile::tempdir().unwrap();
    let protected = home.path().join("Ensemblr");
    let scratch = home.path().join("scratch");
    let alias = home.path().join("aliased.log");
    std::os::unix::fs::symlink(protected.join("daemon.log"), &alias).unwrap();
    for (variable, path) in [
        ("ENSEMBLR_DATA_DIR", protected.join("data")),
        ("ENSEMBLR_LOG_FILE", protected.join("daemon.log")),
        ("ENSEMBLR_LOG_FILE", alias),
    ] {
        let output = timeout(
            PATIENCE,
            tokio::process::Command::new(env!("CARGO_BIN_EXE_ensemblr-daemon"))
                .env_clear()
                .env("HOME", home.path())
                .env("ENSEMBLR_DIRS", &scratch)
                .env("ENSEMBLR_HARNESSES", "0")
                .env(variable, path)
                .kill_on_drop(true)
                .output(),
        )
        .await
        .unwrap()
        .unwrap();
        assert_eq!(
            output.status.code(),
            Some(StartRefusal::ForbiddenPlace.code().into()),
            "{output:?}"
        );
        assert!(!protected.exists(), "{variable}");
        assert!(!scratch.exists(), "{variable}");
    }
}
