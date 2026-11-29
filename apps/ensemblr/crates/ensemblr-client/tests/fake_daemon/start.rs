//! `connect_or_start` with a stand-in for the daemon: a script that
//! records its environment and exits.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use ensemblr_client::{ClientError, StartRefusal, connect_or_start, places};
use ensemblr_core::paths::Places;

use super::{FakeDaemon, within};

/// Where the stand-in writes its environment; set only for the child run
/// of [`the_daemon_gets_the_overrides_and_no_other_ensemblr_variable`].
const DUMP: &str = "FAKE_DAEMON_ENV_DUMP";

/// A daemon program that writes its environment to `$FAKE_DAEMON_ENV_DUMP`
/// and exits 3.
fn failing_daemon(directory: &Path) -> PathBuf {
    let program = directory.join("ensemblr-daemon");
    fs::write(
        &program,
        "#!/bin/sh\nenv > \"$FAKE_DAEMON_ENV_DUMP\"\nexit 3\n",
    )
    .unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    program
}

#[tokio::test]
async fn a_daemon_that_answers_is_connected_to_and_not_started() {
    let daemon = FakeDaemon::bind();
    let places = Places {
        socket: daemon.socket.clone(),
        ..Places::under(Path::new("/nonexistent"))
    };

    let client = async {
        connect_or_start(&places, "test", Path::new("/nonexistent/ensemblr-daemon")).await
    };
    let (_peer, client) = within(async { tokio::join!(daemon.accept(), client) }).await;

    assert_eq!(client.unwrap().socket(), Some(daemon.socket.as_path()));
}

#[tokio::test]
async fn a_daemon_that_stops_as_it_starts_is_reported_with_its_status() {
    let directory = tempfile::tempdir().unwrap();
    let places = Places::under(directory.path());
    let program = failing_daemon(directory.path());

    let error = within(connect_or_start(&places, "test", &program))
        .await
        .unwrap_err();

    assert!(
        matches!(&error, ClientError::DaemonFailed { status: Some(3), log } if *log == places.log_file()),
        "{error:?}"
    );
}

#[tokio::test]
async fn a_daemon_that_refuses_to_start_is_reported_with_its_reason() {
    let directory = tempfile::tempdir().unwrap();
    let places = Places::under(directory.path());
    let program = directory.path().join("ensemblr-daemon");
    let code = StartRefusal::SocketOccupied.code();
    fs::write(&program, format!("#!/bin/sh\nexit {code}\n")).unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();

    let error = within(connect_or_start(&places, "test", &program))
        .await
        .unwrap_err();

    assert!(
        matches!(
            &error,
            ClientError::DaemonRefused { refusal: StartRefusal::SocketOccupied, place: Some(socket), log }
                if *socket == places.socket && *log == places.log_file()
        ),
        "{error:?}"
    );
}

#[tokio::test]
async fn a_daemon_program_that_isnt_there_is_reported() {
    let directory = tempfile::tempdir().unwrap();
    let places = Places::under(directory.path());

    let error = within(connect_or_start(
        &places,
        "test",
        &directory.path().join("nothing"),
    ))
    .await
    .unwrap_err();

    assert!(matches!(error, ClientError::Spawn { .. }), "{error:?}");
}

#[test]
fn the_daemon_gets_the_overrides_and_no_other_ensemblr_variable() {
    let directory = tempfile::tempdir().unwrap();
    let dump = directory.path().join("env");
    let next = directory.path().join("next");

    let mut command = Command::new(std::env::current_exe().unwrap());
    for (name, _) in std::env::vars_os() {
        if name.as_encoded_bytes().starts_with(b"ENSEMBLR_") {
            command.env_remove(name);
        }
    }
    let status = command
        .args([
            "start::the_client_that_starts_the_daemon",
            "--exact",
            "--ignored",
        ])
        .env(DUMP, &dump)
        .env("ENSEMBLR_CONTROL_URL", "http://127.0.0.1:1")
        .env("ENSEMBLR_CONTROL_TOKEN", "x")
        .env("ENSEMBLR_ROOT_PATH", directory.path().join("Ensemblr"))
        .env("ENSEMBLR_DIRS", &next)
        .env("ENSEMBLR_LOG", "debug")
        .env("ENSEMBLR_KEYRING_SERVICE", "ensemblr-local")
        .env("JOURNAL_STREAM", "8:1234")
        .status()
        .unwrap();
    assert!(status.success());

    let env = fs::read_to_string(&dump).unwrap();
    let names: Vec<&str> = env
        .lines()
        .filter_map(|line| line.split_once('=').map(|(name, _)| name))
        .filter(|name| name.starts_with("ENSEMBLR_") || *name == "JOURNAL_STREAM")
        .collect();
    let places = Places::under(&next);
    for (name, place) in [
        ("ENSEMBLR_ROOT", &places.root),
        ("ENSEMBLR_CONFIG_DIR", &places.config_dir),
        ("ENSEMBLR_DATA_DIR", &places.data_dir),
        ("ENSEMBLR_SOCKET", &places.socket),
    ] {
        let line = format!("{name}={}", place.display());
        assert!(env.lines().any(|seen| seen == line), "{line} in {env}");
    }
    let mut names = names;
    names.sort_unstable();
    assert_eq!(
        names,
        [
            "ENSEMBLR_CONFIG_DIR",
            "ENSEMBLR_DATA_DIR",
            "ENSEMBLR_DIRS",
            "ENSEMBLR_KEYRING_SERVICE",
            "ENSEMBLR_LOG",
            "ENSEMBLR_ROOT",
            "ENSEMBLR_SOCKET",
        ]
    );
}

/// Run by the test above, in a process of its own: starts the stand-in
/// daemon from this process's places.
#[tokio::test]
#[ignore = "run by the_daemon_gets_the_overrides_and_no_other_ensemblr_variable"]
async fn the_client_that_starts_the_daemon() {
    let Some(dump) = std::env::var_os(DUMP) else {
        return;
    };
    let directory = tempfile::tempdir().unwrap();
    let program = failing_daemon(directory.path());

    let error = within(connect_or_start(
        &places::places().unwrap(),
        "test",
        &program,
    ))
    .await
    .unwrap_err();

    assert!(
        matches!(error, ClientError::DaemonFailed { .. }),
        "{error:?}"
    );
    assert!(Path::new(&dump).exists());
}
