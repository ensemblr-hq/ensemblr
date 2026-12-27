//! The Fleet in one or two daemons (phase 19, D2): where it listens, who it
//! admits at the handshake, and the tunnel socket an app reaches a member
//! through. The Fleet's own Done-when tests come in part D5.
//!
//! Every daemon is in its own temporary places, listens on loopback at port
//! 0 and keeps its secrets in memory: nothing reads the user's keyring.

#![expect(clippy::unwrap_used, reason = "a test fails on a broken fixture")]

use crate::support::PATIENCE;
use crate::support::fleet::{CHANNEL, Node, address, held_entry, open_tunnel, status_over};
use std::net::Ipv4Addr;
use std::os::unix::fs::MetadataExt;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::task::{Context, Poll};

use ensemblr_core::fleet::{FleetMember, MachineKey};
use ensemblr_fleet::{FleetError, MachineSecret};
use ensemblr_protocol::frame::write_message;
use ensemblr_protocol::handshake::Hello;
use ensemblr_protocol::{PROTOCOL_VERSION, TunnelAnswer, TunnelFailure};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, ReadBuf};
use tokio::net::TcpStream;
use tokio::time::timeout;

/// A Machine listening on loopback that has joined, and its own entry.
async fn joined() -> (Node, FleetMember) {
    let node = Node::start().await;
    let me = node.client.fleet_join().await.unwrap();
    (node, me)
}

/// Both know each other, as after "Add to my Fleet".
async fn introduce(a: &Node, b: &Node) {
    let from_a = a.client.fleet_view().await.unwrap().list;
    let from_b = b.client.fleet_view().await.unwrap().list;
    a.client.fleet_merge(from_b).await.unwrap();
    b.client.fleet_merge(from_a).await.unwrap();
}

/// A stream that counts the bytes read from it.
struct Counting {
    inner: TcpStream,
    read: Arc<AtomicUsize>,
}

impl AsyncRead for Counting {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<std::io::Result<()>> {
        let before = buf.filled().len();
        let polled = Pin::new(&mut self.inner).poll_read(cx, buf);
        self.read
            .fetch_add(buf.filled().len() - before, Ordering::SeqCst);
        polled
    }
}

impl AsyncWrite for Counting {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<std::io::Result<usize>> {
        Pin::new(&mut self.inner).poll_write(cx, buf)
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.inner).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.inner).poll_shutdown(cx)
    }
}

/// Joining twice changes nothing.
#[tokio::test(flavor = "multi_thread")]
async fn a_joined_machine_listens_where_it_was_told_and_lists_that() {
    let (node, me) = joined().await;

    let view = node.client.fleet_view().await.unwrap();

    assert_eq!(view.listening.len(), 1);
    assert_eq!(view.listening[0].ip(), Ipv4Addr::LOCALHOST);
    assert_ne!(view.listening[0].port(), 0);
    assert_eq!(me.port, view.listening[0].port());
    assert_eq!(me.addresses, vec![Ipv4Addr::LOCALHOST]);
    assert_eq!(view.listen_problem, None);
    assert_eq!(view.me.as_ref(), Some(&me));
    assert_eq!(node.client.fleet_join().await.unwrap(), me);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_machine_that_never_joined_listens_nowhere_and_refuses_the_rest() {
    let node = Node::unconfigured().await;

    let view = node.client.fleet_view().await.unwrap();
    assert!(view.me.is_none() && view.listening.is_empty());
    assert!(node.client.fleet_merge(view.list.clone()).await.is_err());
    assert!(
        node.client
            .fleet_set_hostnames(vec!["x.test".to_owned()])
            .await
            .is_err()
    );
    let (_, answer) = open_tunnel(
        &node.tunnel(),
        MachineKey([7; 32]),
        vec!["127.0.0.1:9".parse().unwrap()],
    )
    .await;
    assert_eq!(
        answer,
        TunnelAnswer::Failed {
            failure: TunnelFailure::NotJoined
        }
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn an_unknown_key_is_dropped_and_no_byte_is_sent_back() {
    let (node, me) = joined().await;
    let stranger = MachineSecret::generate().unwrap();
    let read = Arc::new(AtomicUsize::new(0));
    let stream = Counting {
        inner: TcpStream::connect(address(&me)).await.unwrap(),
        read: Arc::clone(&read),
    };

    let refused = ensemblr_fleet::connect(stream, &stranger, &me.key, CHANNEL).await;

    assert!(matches!(refused, Err(FleetError::Closed)), "{refused:?}");
    assert_eq!(read.load(Ordering::SeqCst), 0);
    drop(node);
}

#[tokio::test(flavor = "multi_thread")]
async fn plain_protocol_bytes_on_the_fleet_port_get_nothing_back() {
    let (_node, me) = joined().await;
    let mut stream = TcpStream::connect(address(&me)).await.unwrap();
    let hello = Hello {
        protocol: PROTOCOL_VERSION,
        client: "not noise".to_owned(),
        offer_cutover_review: false,
    };

    write_message(&mut stream, &hello).await.unwrap();
    let mut received = Vec::new();
    let read = timeout(PATIENCE, stream.read_to_end(&mut received)).await;

    assert!(read.is_ok(), "the daemon kept a plain connection open");
    assert!(received.is_empty(), "{received:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_caller_of_another_wire_version_is_told_the_responders() {
    let (_node, me) = joined().await;
    let stranger = MachineSecret::generate().unwrap();
    let stream = TcpStream::connect(address(&me)).await.unwrap();

    let refused =
        ensemblr_fleet::connect_with_version(stream, &stranger, &me.key, CHANNEL, 2).await;

    assert!(
        matches!(refused, Err(FleetError::Version { theirs: 1, .. })),
        "{refused:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_member_is_served_and_a_removed_one_is_cut_off_and_refused() {
    let (node, me) = joined().await;
    let secret = MachineSecret::generate().unwrap();
    let mut list = node.client.fleet_view().await.unwrap().list;
    list.members
        .insert(secret.public(), held_entry(&secret, me.key));
    node.client.fleet_merge(list).await.unwrap();

    let tcp = TcpStream::connect(address(&me)).await.unwrap();
    let stream = ensemblr_fleet::connect(tcp, &secret, &me.key, CHANNEL)
        .await
        .unwrap();
    let (mut reader, mut writer) = stream.into_split();
    let status = status_over(&mut reader, &mut writer).await;
    assert_eq!(status.environment, me.environment);

    node.client.fleet_remove(secret.public()).await.unwrap();

    let mut rest = Vec::new();
    let ended = timeout(PATIENCE, reader.read_to_end(&mut rest)).await;
    assert!(
        ended.is_ok(),
        "the removed Machine's connection stayed open"
    );
    let tcp = TcpStream::connect(address(&me)).await.unwrap();
    let again = ensemblr_fleet::connect(tcp, &secret, &me.key, CHANNEL).await;
    assert!(matches!(again, Err(FleetError::Closed)), "{again:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn the_tunnel_reaches_a_member_and_runs_hello_through_it() {
    let ((a, _), (b, b_me)) = (joined().await, joined().await);
    introduce(&a, &b).await;

    let (mut stream, answer) = open_tunnel(&a.tunnel(), b_me.key, vec![address(&b_me)]).await;

    assert!(matches!(answer, TunnelAnswer::Open { .. }), "{answer:?}");
    let (mut reader, mut writer) = stream.split();
    let status = status_over(&mut reader, &mut writer).await;
    assert_eq!(status.environment, b_me.environment);
}

/// Where another Machine answers, its handshake closes on this one.
#[tokio::test(flavor = "multi_thread")]
async fn the_tunnel_says_why_a_member_isnt_reached() {
    let ((a, _), (b, b_me)) = (joined().await, joined().await);
    introduce(&a, &b).await;
    let closed = {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        listener.local_addr().unwrap()
    };

    let (_, nothing) = open_tunnel(&a.tunnel(), b_me.key, vec![closed]).await;
    let (_, other) = open_tunnel(&a.tunnel(), MachineKey([9; 32]), vec![address(&b_me)]).await;

    assert!(
        matches!(
            nothing,
            TunnelAnswer::Failed {
                failure: TunnelFailure::Unreachable { .. }
            }
        ),
        "{nothing:?}"
    );
    assert_eq!(
        other,
        TunnelAnswer::Failed {
            failure: TunnelFailure::NotAdmitted
        }
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn the_tunnel_socket_and_its_directory_are_private_to_the_user() {
    let node = Node::unconfigured().await;
    let socket = node.tunnel();

    assert_eq!(std::fs::metadata(&socket).unwrap().mode() & 0o777, 0o600);
    let directory = socket.parent().unwrap();
    assert_eq!(std::fs::metadata(directory).unwrap().mode() & 0o777, 0o700);
}
