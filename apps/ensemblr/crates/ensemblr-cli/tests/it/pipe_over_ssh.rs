//! `ensemblr daemon pipe` over a real `sshd` on loopback (ADR 0193, phase
//! 19 part B3). Everything lives in a temporary folder: the host and user
//! keys come from `ssh-keygen`, the client reads `-F <its own config>` and
//! a known-hosts file of its own, with no agent and only the test's keys,
//! so nothing reads `~/.ssh`, `/etc/ssh` or the real Ensemblr folders.
//!
//! Without `sshd` and `ssh-keygen` a test skips, unless
//! `ENSEMBLR_REQUIRE_SSHD` is set, as `just signoff` sets it.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::sync::Arc;

use ensemblr_client::{Askpass, Client, ClientError, Dial, DialError, Older};
use ensemblr_daemon::{Config, Daemon};
use ensemblr_protocol::PROTOCOL_VERSION;
use ensemblr_protocol::frame::{read_message, write_message};
use ensemblr_protocol::handshake::{Hello, HelloReply};
use tokio::net::UnixListener;
use tokio::time::timeout;

use crate::support::{PASSPHRASE, PATIENCE, World};

/// A daemon in this process on the far places.
async fn daemon(world: &World) -> Daemon {
    let config = Config {
        harnesses: false,
        ..Config::new(world.far())
    };
    Daemon::start(config).await.unwrap()
}

/// Binds `world`'s far socket to something that answers every handshake with
/// `Rejected { protocol }`.
fn refuse_with(world: &World, protocol: u32) {
    let socket = world.far().socket;
    fs::create_dir_all(socket.parent().unwrap()).unwrap();
    let listener = UnixListener::bind(&socket).unwrap();
    tokio::spawn(async move {
        while let Ok((mut stream, _)) = listener.accept().await {
            tokio::spawn(async move {
                let _hello: Option<Hello> = read_message(&mut stream).await.unwrap_or(None);
                let reply = HelloReply::Rejected {
                    protocol,
                    reason: "protocol_mismatch".to_owned(),
                };
                let _ = write_message(&mut stream, &reply).await;
            });
        }
    });
}

#[tokio::test]
async fn a_daemon_over_ssh_answers() {
    let Some(world) = World::new().await else {
        return;
    };
    let daemon = daemon(&world).await;

    let client = world.connect(&world.pipe_command()).await.unwrap();

    assert_eq!(
        client.route(),
        format!("ssh://{}@127.0.0.1:{}", world.user, world.port)
    );
    assert!(client.status().await.is_ok());
    drop(client);
    daemon.shutdown().await;
}

#[tokio::test]
async fn an_older_environment_is_named() {
    let Some(world) = World::new().await else {
        return;
    };
    refuse_with(&world, PROTOCOL_VERSION - 1);

    let error = world.connect(&world.pipe_command()).await.unwrap_err();

    assert!(
        matches!(error, ClientError::Incompatible { .. }),
        "{error:?}"
    );
    assert_eq!(error.older(), Some(Older::Environment));
}

#[tokio::test]
async fn an_older_app_is_named() {
    let Some(world) = World::new().await else {
        return;
    };
    refuse_with(&world, PROTOCOL_VERSION + 1);

    let error = world.connect(&world.pipe_command()).await.unwrap_err();

    assert_eq!(error.older(), Some(Older::App));
}

#[tokio::test]
async fn a_cli_without_pipe_is_named_older() {
    let Some(world) = World::new().await else {
        return;
    };

    let error = world
        .connect("sh -c 'echo \"error: unrecognized subcommand pipe\" >&2; exit 2'")
        .await
        .unwrap_err();

    assert!(
        matches!(error, ClientError::Unroutable(DialError::NoPipe { .. })),
        "{error:?}"
    );
}

#[tokio::test]
async fn a_failing_pipe_reports_its_failure() {
    let Some(world) = World::new().await else {
        return;
    };
    // A banner of the failed kind, as `ensemblr daemon pipe` writes it.
    let command =
        r#"echo 'ENSEMBLR-PIPE-FAILED {"kind":"spawn","message":"nope","log_tail":["a"]}'; exit 1"#;

    let error = world.connect(command).await.unwrap_err();

    assert!(
        matches!(&error, ClientError::Unroutable(DialError::Pipe { failure, .. }) if failure.kind == "spawn" && failure.log_tail == ["a"]),
        "{error:?}"
    );
}

#[tokio::test]
async fn a_passphrase_reaches_ssh_through_askpass() {
    let Some(world) = World::new().await else {
        return;
    };
    let daemon = daemon(&world).await;
    let program = world.dir().join("askpass.sh");
    fs::write(
        &program,
        format!("#!/bin/sh\nprintf '%s\\n' '{PASSPHRASE}'\n"),
    )
    .unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    let askpass = Askpass {
        program,
        variable: ("ENSEMBLR_ASKPASS".to_owned(), "socket\ttoken".to_owned()),
    };

    // Without askpass `ssh` may not ask, so the key it can't open fails.
    let refused = Client::dial(
        Arc::new(world.dial(&world.passphrase_key, &world.pipe_command(), None)),
        "test",
    )
    .await
    .unwrap_err();
    assert!(
        matches!(refused, ClientError::Unroutable(DialError::Ssh { .. })),
        "{refused:?}"
    );

    let dial: Arc<dyn Dial> =
        Arc::new(world.dial(&world.passphrase_key, &world.pipe_command(), Some(askpass)));
    let client = timeout(PATIENCE, Client::dial(dial, "test"))
        .await
        .unwrap()
        .unwrap();

    assert!(client.status().await.is_ok());
    drop(client);
    daemon.shutdown().await;
}
