//! The daemon's server through its socket, frame by frame: the single
//! instance, the handshake, `Status`, `Stop` and the subscription lane.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use std::fs;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

use ensemblr_core::paths::Places;
use ensemblr_core::product::{Channel, PackageManager, Product, UpdatePolicy};
use ensemblr_daemon::{Config, Daemon, StartError};
use ensemblr_protocol::frame::{read_message, write_frame, write_message};
use ensemblr_protocol::handshake::{
    Hello, HelloReply, NOT_A_CLIENT, PROTOCOL_MISMATCH, PROTOCOL_VERSION,
};
use ensemblr_protocol::{ClientFrame, Failure, Outcome, Request, RequestId, Response, ServerFrame};
use tempfile::TempDir;
use tokio::net::UnixStream;
use tokio::time::timeout;

/// Long enough for a slow machine, short enough that a hang fails the test.
const PATIENCE: Duration = Duration::from_secs(10);

/// The config of a daemon on `places`, which looks for no Harness.
fn config(places: Places) -> Config {
    Config {
        harnesses: false,
        ..Config::new(places)
    }
}

/// A daemon on places under a temporary directory.
async fn daemon() -> (TempDir, Daemon) {
    let directory = tempfile::tempdir().unwrap();
    let daemon = Daemon::start(config(Places::under(directory.path())))
        .await
        .unwrap();
    (directory, daemon)
}

/// A connection that has said hello and been welcomed.
async fn connect(socket: &Path) -> UnixStream {
    let mut stream = UnixStream::connect(socket).await.unwrap();
    write_message(&mut stream, &Hello::new("server tests"))
        .await
        .unwrap();
    let reply: HelloReply = read_message(&mut stream).await.unwrap().unwrap();
    assert!(matches!(reply, HelloReply::Welcome { protocol, .. } if protocol == PROTOCOL_VERSION));
    stream
}

/// Sends `request` as `id` and reads the frame that answers it.
async fn ask(stream: &mut UnixStream, id: u64, request: Request) -> Outcome {
    let frame = ClientFrame {
        id: RequestId(id),
        request,
    };
    write_message(stream, &frame).await.unwrap();
    loop {
        let frame: ServerFrame = timeout(PATIENCE, read_message(stream))
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        if let ServerFrame::Response {
            id: answered,
            outcome,
        } = frame
            && answered == RequestId(id)
        {
            return outcome;
        }
    }
}

/// `ensemblr-daemon` on `dirs`, with no inherited `ENSEMBLR_*` but those
/// in `env`, looking for no Harness.
fn daemon_process(dirs: &Path, env: &[(&str, &Path)]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_ensemblr-daemon"));
    for (name, _) in std::env::vars_os() {
        if name.as_encoded_bytes().starts_with(b"ENSEMBLR_") || name == "JOURNAL_STREAM" {
            command.env_remove(name);
        }
    }
    command
        .env("ENSEMBLR_DIRS", dirs)
        .env("ENSEMBLR_HARNESSES", "0")
        .envs(env.iter().copied());
    command
}

#[tokio::test]
async fn a_second_daemon_on_the_same_socket_is_refused() {
    let (directory, first) = daemon().await;

    let second = Daemon::start(config(Places::under(directory.path()))).await;

    assert!(
        matches!(&second, Err(StartError::InUse { socket }) if socket == first.socket()),
        "{second:?}"
    );
    first.shutdown().await;
}

/// A second daemon with a different socket cannot use the live daemon's data.
#[tokio::test]
async fn a_second_daemon_with_the_same_data_is_refused() {
    let (directory, first) = daemon().await;
    let socket = directory.path().join("other.sock");
    let places = Places {
        socket: socket.clone(),
        ..Places::under(directory.path())
    };

    let second = Daemon::start(config(places.clone())).await;
    assert!(matches!(second, Err(StartError::DataInUse { path }) if path == places.data_dir));
    assert!(!socket.exists());
    connect(first.socket()).await;
    first.shutdown().await;

    Daemon::start(config(places))
        .await
        .unwrap()
        .shutdown()
        .await;
}

#[tokio::test]
async fn a_second_daemon_process_that_loses_the_socket_exits_0() {
    let (directory, first) = daemon().await;

    let status = tokio::task::spawn_blocking({
        let dirs = directory.path().to_owned();
        move || daemon_process(&dirs, &[]).status().unwrap()
    })
    .await
    .unwrap();

    assert!(status.success(), "{status:?}");
    // The first daemon still serves.
    connect(first.socket()).await;
    first.shutdown().await;
}

#[test]
fn a_daemon_on_the_installed_apps_places_in_a_scratch_run_refuses_to_start_and_touches_nothing() {
    let directory = tempfile::tempdir().unwrap();
    let home = directory.path().join("home");
    fs::create_dir(&home).unwrap();
    let theirs = home.join("Ensemblr");

    let status = daemon_process(
        &directory.path().join("next-alias"),
        &[("HOME", &home), ("ENSEMBLR_ROOT", &theirs)],
    )
    .status()
    .unwrap();

    assert!(!status.success());
    assert!(!theirs.exists());
    assert!(!directory.path().join("next/run/daemon.sock").exists());
}

#[cfg(unix)]
#[test]
fn a_scratch_daemon_refuses_a_not_yet_created_place_through_the_installed_apps_symlink() {
    use std::os::unix::fs::symlink;

    let directory = tempfile::tempdir().unwrap();
    let home = directory.path().join("home-alias");
    let release = home.join("Ensemblr");
    fs::create_dir_all(&release).unwrap();
    let alias = directory.path().join("alias");
    symlink(&release, &alias).unwrap();
    let through_alias = alias.join("not-created-yet");

    let status = daemon_process(
        &directory.path().join("next"),
        &[("HOME", &home), ("ENSEMBLR_ROOT", &through_alias)],
    )
    .status()
    .unwrap();

    assert!(!status.success());
    assert!(!through_alias.exists());
    assert!(!directory.path().join("next-alias/run/daemon.sock").exists());

    let home = directory.path().join("home-protected");
    fs::create_dir(&home).unwrap();
    let physical_release = directory.path().join("physical-release");
    fs::create_dir(&physical_release).unwrap();
    symlink(&physical_release, home.join("Ensemblr")).unwrap();
    let direct_target = physical_release.join("not-created-yet");

    let status = daemon_process(
        &directory.path().join("next-protected"),
        &[("HOME", &home), ("ENSEMBLR_ROOT", &direct_target)],
    )
    .status()
    .unwrap();

    assert!(!status.success());
    assert!(!direct_target.exists());
    assert!(
        !directory
            .path()
            .join("next-protected/run/daemon.sock")
            .exists()
    );
}

#[tokio::test]
async fn a_client_on_another_protocol_version_is_rejected_with_a_code() {
    let (_directory, daemon) = daemon().await;
    let mut stream = UnixStream::connect(daemon.socket()).await.unwrap();

    let hello = Hello {
        protocol: PROTOCOL_VERSION + 1,
        client: "from the future".to_owned(),
        offer_cutover_review: false,
    };
    write_message(&mut stream, &hello).await.unwrap();
    let reply: HelloReply = read_message(&mut stream).await.unwrap().unwrap();

    assert_eq!(
        reply,
        HelloReply::Rejected {
            protocol: PROTOCOL_VERSION,
            reason: PROTOCOL_MISMATCH.to_owned(),
        }
    );
    assert!(
        read_message::<ServerFrame, _>(&mut stream)
            .await
            .unwrap()
            .is_none()
    );
    daemon.shutdown().await;
}

#[tokio::test]
async fn something_that_isnt_a_hello_is_rejected_as_not_a_client() {
    let (_directory, daemon) = daemon().await;
    let mut stream = UnixStream::connect(daemon.socket()).await.unwrap();

    write_frame(&mut stream, b"[1, 2, 3]").await.unwrap();
    let reply: HelloReply = read_message(&mut stream).await.unwrap().unwrap();

    assert!(
        matches!(&reply, HelloReply::Rejected { reason, .. } if reason == NOT_A_CLIENT),
        "{reply:?}"
    );
    daemon.shutdown().await;
}

#[tokio::test]
async fn status_says_which_daemon_this_is_and_where_it_keeps_things() {
    let directory = tempfile::tempdir().unwrap();
    let product = Product {
        channel: Channel::Release,
        update_policy: UpdatePolicy::ManagedExternally(PackageManager::Nix),
    };
    let daemon = Daemon::start(Config {
        product,
        harnesses: false,
        ..Config::new(Places::under(directory.path()))
    })
    .await
    .unwrap();
    let mut stream = connect(daemon.socket()).await;

    let outcome = ask(&mut stream, 1, Request::Status).await;

    let Outcome::Ok(Response::Status { status }) = outcome else {
        panic!("expected a status, got {outcome:?}");
    };
    assert_eq!(status.version, env!("CARGO_PKG_VERSION"));
    assert_eq!(status.product, product);
    assert_eq!(status.pid, std::process::id());
    assert_eq!(status.places, Places::under(directory.path()));
    daemon.shutdown().await;
}

#[tokio::test]
async fn ending_a_subscription_that_was_never_opened_is_refused() {
    let (_directory, daemon) = daemon().await;
    let mut stream = connect(daemon.socket()).await;

    let outcome = ask(
        &mut stream,
        1,
        Request::Unsubscribe {
            subscription: RequestId(41),
        },
    )
    .await;

    assert_eq!(outcome, Outcome::Err(Failure::UnknownSubscription));
    daemon.shutdown().await;
}

#[tokio::test]
async fn stop_is_answered_then_the_daemon_stops_and_its_socket_goes() {
    let (_directory, daemon) = daemon().await;
    let socket = daemon.socket().to_owned();
    let mut stream = connect(&socket).await;

    let outcome = ask(&mut stream, 7, Request::Stop).await;
    assert_eq!(outcome, Outcome::Ok(Response::Done));
    timeout(PATIENCE, daemon.stopped()).await.unwrap();
    timeout(PATIENCE, daemon.shutdown()).await.unwrap();

    assert!(!socket.exists());
    let end = timeout(PATIENCE, read_message::<ServerFrame, _>(&mut stream))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(end, None);
}

#[tokio::test]
async fn a_file_where_the_socket_goes_is_left_alone() {
    let directory = tempfile::tempdir().unwrap();
    let places = Places::under(directory.path());
    fs::create_dir_all(places.socket.parent().unwrap()).unwrap();
    fs::write(&places.socket, "keep me").unwrap();

    let started = Daemon::start(config(places.clone())).await;

    assert!(
        matches!(started, Err(StartError::Occupied { .. })),
        "{started:?}"
    );
    assert_eq!(fs::read_to_string(&places.socket).unwrap(), "keep me");
}

#[tokio::test]
async fn a_daemon_that_stopped_leaves_room_for_the_next() {
    let (directory, first) = daemon().await;
    first.shutdown().await;

    let second = Daemon::start(config(Places::under(directory.path())))
        .await
        .unwrap();

    connect(second.socket()).await;
    second.shutdown().await;
}
