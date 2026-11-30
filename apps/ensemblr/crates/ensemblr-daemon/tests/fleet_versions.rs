//! The Versions Done-when line, on the Fleet's route (phase 19, D5): "An app
//! and a daemon on different protocol versions refuse each other on both
//! routes, and the app names the older side." The SSH route is
//! `ensemblr-cli`'s `pipe_over_ssh`. The Fleet has two versions that can
//! differ: its own wire version (the preamble, ADR 0192) and the protocol
//! that runs inside it (ADR 0105). Each is refused, and each names the older
//! side.
//!
//! The "member" that speaks another version is a real Noise responder on
//! loopback (`ensemblr-fleet`'s `test-support`); the app's side is a real
//! daemon's tunnel socket and the real `FleetDial`.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod fleet_support;

use ensemblr_client::{ClientError, DialError, Older, TunnelFailure};
use ensemblr_core::fleet::FleetMember;
use ensemblr_fleet::{FleetError, MachineSecret, WIRE_VERSION};
use ensemblr_protocol::PROTOCOL_VERSION;
use ensemblr_protocol::frame::{read_message, write_message};
use ensemblr_protocol::handshake::{Hello, HelloReply, PROTOCOL_MISMATCH};
use fleet_support::{CHANNEL, Node, address, app_over_fleet, held_entry};
use tokio::io::AsyncReadExt;
use tokio::net::{TcpListener, TcpStream};

/// Something on loopback that speaks the Fleet as `secret`'s Machine would,
/// and what `serve` does with each connection once its handshake completes.
/// Answers the member entry the app would have for it.
async fn member<F>(
    secret: MachineSecret,
    handshake: impl Fn(TcpStream, MachineSecret) -> F + Send + Sync + 'static,
) -> FleetMember
where
    F: Future<Output = ()> + Send + 'static,
{
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let local = listener.local_addr().unwrap();
    let key = secret.public();
    let mut entry = held_entry(&secret, key);
    entry.addresses = vec![local.ip()];
    entry.port = local.port();
    let bytes = secret.to_bytes();
    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            let secret = MachineSecret::from_bytes(&bytes).unwrap();
            tokio::spawn(handshake(stream, secret));
        }
    });
    entry
}

/// A joined Machine, whose tunnel an app dials through.
async fn app_machine() -> Node {
    let node = Node::start().await;
    node.client.fleet_join().await.unwrap();
    node
}

/// A member whose Fleet wire version is `version`.
async fn member_on_wire_version(version: u16) -> FleetMember {
    member(
        MachineSecret::generate().unwrap(),
        move |stream, secret| async move {
            let _ =
                ensemblr_fleet::accept_with_version(stream, &secret, CHANNEL, |_| true, version)
                    .await;
        },
    )
    .await
}

/// A member whose Fleet handshake completes and whose daemon rejects every
/// `Hello`, saying it speaks `protocol`.
async fn member_on_protocol(protocol: u32) -> FleetMember {
    member(
        MachineSecret::generate().unwrap(),
        move |stream, secret| async move {
            let Ok((_peer, stream)) = ensemblr_fleet::accept_with_version(
                stream,
                &secret,
                CHANNEL,
                |_| true,
                WIRE_VERSION,
            )
            .await
            else {
                return;
            };
            let (mut reader, mut writer) = stream.into_split();
            let _hello: Option<Hello> = read_message(&mut reader).await.unwrap_or(None);
            let reply = HelloReply::Rejected {
                protocol,
                reason: PROTOCOL_MISMATCH.to_owned(),
            };
            let _ = write_message(&mut writer, &reply).await;
        },
    )
    .await
}

fn fleet_failure(error: &ClientError) -> Option<&TunnelFailure> {
    match error {
        ClientError::Unroutable(DialError::Fleet { failure, .. }) => Some(failure),
        _ => None,
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_member_on_a_newer_fleet_wire_is_refused_and_the_app_is_named_older() {
    let app = app_machine().await;
    let newer = member_on_wire_version(WIRE_VERSION + 1).await;

    let error = app_over_fleet(&app.tunnel(), &newer).await.unwrap_err();

    assert!(
        matches!(
            fleet_failure(&error),
            Some(TunnelFailure::FleetVersion { ours, theirs })
                if *ours == WIRE_VERSION && *theirs == WIRE_VERSION + 1
        ),
        "{error:?}"
    );
    assert_eq!(error.older(), Some(Older::App));
    assert!(!error.is_transient());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_member_on_an_older_fleet_wire_is_refused_and_the_environment_is_named_older() {
    let app = app_machine().await;
    let older = member_on_wire_version(WIRE_VERSION - 1).await;

    let error = app_over_fleet(&app.tunnel(), &older).await.unwrap_err();

    assert!(
        matches!(
            fleet_failure(&error),
            Some(TunnelFailure::FleetVersion { ours, theirs })
                if *ours == WIRE_VERSION && *theirs == WIRE_VERSION - 1
        ),
        "{error:?}"
    );
    assert_eq!(error.older(), Some(Older::Environment));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_member_on_the_same_fleet_wire_is_not_a_version_refusal() {
    // The control: the refusals above come from the version, not from the
    // fixture. This member agrees on the wire and then hangs up.
    let app = app_machine().await;
    let same = member_on_wire_version(WIRE_VERSION).await;

    let error = app_over_fleet(&app.tunnel(), &same).await.unwrap_err();

    assert!(
        !matches!(
            fleet_failure(&error),
            Some(TunnelFailure::FleetVersion { .. })
        ),
        "{error:?}"
    );
    assert_eq!(error.older(), None);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_daemon_on_a_newer_protocol_inside_the_fleet_is_refused_and_the_app_is_named_older() {
    let app = app_machine().await;
    let newer = member_on_protocol(PROTOCOL_VERSION + 1).await;

    let error = app_over_fleet(&app.tunnel(), &newer).await.unwrap_err();

    assert!(
        matches!(&error, ClientError::Incompatible { daemon, .. } if *daemon == PROTOCOL_VERSION + 1),
        "{error:?}"
    );
    assert_eq!(error.older(), Some(Older::App));
    assert!(
        error.to_string().contains("this client is older"),
        "{error}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_daemon_on_an_older_protocol_inside_the_fleet_is_refused_and_the_environment_is_named_older()
 {
    let app = app_machine().await;
    let older = member_on_protocol(PROTOCOL_VERSION - 1).await;

    let error = app_over_fleet(&app.tunnel(), &older).await.unwrap_err();

    assert!(
        matches!(&error, ClientError::Incompatible { daemon, .. } if *daemon == PROTOCOL_VERSION - 1),
        "{error:?}"
    );
    assert_eq!(error.older(), Some(Older::Environment));
    assert!(error.to_string().contains("the daemon is older"), "{error}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_real_daemon_refuses_another_protocol_over_the_fleet_and_says_its_own() {
    let node = app_machine().await;
    let entry = node.entry().await;
    // This test is a member of the Fleet that speaks a protocol of its own.
    let secret = MachineSecret::generate().unwrap();
    let mut list = node.client.fleet_view().await.unwrap().list;
    list.members
        .insert(secret.public(), held_entry(&secret, entry.key));
    node.client.fleet_merge(list).await.unwrap();

    for protocol in [PROTOCOL_VERSION + 1, PROTOCOL_VERSION - 1] {
        let tcp = TcpStream::connect(address(&entry)).await.unwrap();
        let stream = ensemblr_fleet::connect(tcp, &secret, &entry.key, CHANNEL)
            .await
            .unwrap();
        let (mut reader, mut writer) = stream.into_split();
        let hello = Hello {
            protocol,
            client: "fleet-versions-test".to_owned(),
            offer_cutover_review: false,
        };
        write_message(&mut writer, &hello).await.unwrap();

        let reply: Option<HelloReply> = read_message(&mut reader).await.unwrap();

        assert!(
            matches!(
                &reply,
                Some(HelloReply::Rejected { protocol: theirs, reason })
                    if *theirs == PROTOCOL_VERSION && reason == PROTOCOL_MISMATCH
            ),
            "protocol {protocol}: {reply:?}"
        );
        let mut rest = Vec::new();
        reader.read_to_end(&mut rest).await.unwrap();
        assert_eq!(rest, Vec::<u8>::new());
    }
    // A caller on another Fleet wire version never reaches the protocol.
    let tcp = TcpStream::connect(address(&entry)).await.unwrap();
    let refused =
        ensemblr_fleet::connect_with_version(tcp, &secret, &entry.key, CHANNEL, WIRE_VERSION + 1)
            .await;
    assert!(
        matches!(
            refused,
            Err(FleetError::Version { theirs, .. }) if theirs == WIRE_VERSION
        ),
        "{refused:?}"
    );
}
