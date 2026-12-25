//! The Fleet in one or two daemons (phase 19, D2): where it listens, who it
//! admits at the handshake, and the tunnel socket an app reaches a member
//! through. The Fleet's own Done-when tests come in part D5.
//!
//! Every daemon is in its own temporary places, listens on loopback at port
//! 0 and keeps its secrets in memory: nothing reads the user's keyring.

#![expect(clippy::unwrap_used, reason = "a test fails on a broken fixture")]

use std::net::{Ipv4Addr, SocketAddr};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::task::{Context, Poll};
use std::time::Duration;

use ensemblr_client::Client;
use ensemblr_core::EnvironmentId;
use ensemblr_core::fleet::{FleetMember, Listen, ListenSetting, MachineKey};
use ensemblr_core::paths::Places;
use ensemblr_core::product::Channel;
use ensemblr_daemon::{Config, Daemon};
use ensemblr_fleet::{FleetError, MachineSecret};
use ensemblr_protocol::frame::{read_message, write_message};
use ensemblr_protocol::handshake::{Hello, HelloReply};
use ensemblr_protocol::{
    ClientFrame, Outcome, PROTOCOL_VERSION, Request, RequestId, Response, ServerFrame,
    TunnelAnswer, TunnelFailure, TunnelRequest, parse_tunnel_line, tunnel_line,
};
use tempfile::TempDir;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, ReadBuf};
use tokio::net::{TcpStream, UnixStream};
use tokio::time::timeout;

const CHANNEL: Channel = Channel::Release;

struct Node {
    _daemon: Daemon,
    client: Client,
    places: Places,
    _top: TempDir,
}

impl Node {
    async fn start() -> Self {
        let top = tempfile::tempdir().unwrap();
        let places = Places::under(&top.path().join("dirs"));
        let config = Config {
            harnesses: false,
            ..Config::new(places.clone()).without_file_watching()
        };
        let daemon = Daemon::start(config).await.unwrap();
        let client = Client::connect(daemon.socket(), "fleet-daemon-test")
            .await
            .unwrap();
        Self {
            _daemon: daemon,
            client,
            places,
            _top: top,
        }
    }

    /// Listening on loopback at any port, and joined.
    async fn joined() -> (Self, FleetMember) {
        let node = Self::start().await;
        node.client
            .fleet_set_listen(ListenSetting {
                mode: Listen::Addresses(vec![Ipv4Addr::LOCALHOST.into()]),
                port: Some(0),
            })
            .await
            .unwrap();
        let me = node.client.fleet_join().await.unwrap();
        (node, me)
    }

    fn tunnel(&self) -> PathBuf {
        self.places.fleet_tunnel_socket()
    }
}

fn address(member: &FleetMember) -> SocketAddr {
    SocketAddr::new(member.addresses[0], member.port)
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

/// A member of `node`'s list that this test holds the key of.
fn stranger_entry(secret: &MachineSecret, added_by: MachineKey) -> FleetMember {
    FleetMember {
        key: secret.public(),
        environment: EnvironmentId::from_uuid(uuid_v7()),
        name: "a test Machine".to_owned(),
        added_by,
        revision: 1,
        addresses: Vec::new(),
        hostnames: Vec::new(),
        port: 0,
    }
}

fn uuid_v7() -> uuid::Uuid {
    uuid::Uuid::now_v7()
}

/// Asks `socket` for a tunnel to `key`; the answer and the open stream.
async fn open_tunnel(
    socket: &Path,
    key: MachineKey,
    addresses: Vec<SocketAddr>,
) -> (UnixStream, TunnelAnswer) {
    let mut stream = UnixStream::connect(socket).await.unwrap();
    let request = TunnelRequest::new(key, addresses, Vec::new());
    stream
        .write_all(&tunnel_line(&request).unwrap())
        .await
        .unwrap();
    let mut line = Vec::new();
    loop {
        let byte = timeout(Duration::from_secs(15), stream.read_u8())
            .await
            .unwrap()
            .unwrap();
        line.push(byte);
        if byte == b'\n' {
            break;
        }
    }
    (stream, parse_tunnel_line(&line).unwrap())
}

#[tokio::test(flavor = "multi_thread")]
async fn a_joined_machine_listens_where_it_was_told_and_lists_that() {
    let (node, me) = Node::joined().await;

    let view = node.client.fleet_view().await.unwrap();

    assert_eq!(view.listening.len(), 1);
    assert_eq!(view.listening[0].ip(), Ipv4Addr::LOCALHOST);
    assert_ne!(view.listening[0].port(), 0);
    assert_eq!(me.port, view.listening[0].port());
    assert_eq!(me.addresses, vec![Ipv4Addr::LOCALHOST]);
    assert_eq!(view.listen_problem, None);
    assert_eq!(view.me.as_ref(), Some(&me));
    // Joining twice changes nothing.
    assert_eq!(node.client.fleet_join().await.unwrap(), me);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_machine_that_never_joined_listens_nowhere_and_refuses_the_rest() {
    let node = Node::start().await;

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
    let (node, me) = Node::joined().await;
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
    let (_node, me) = Node::joined().await;
    let mut stream = TcpStream::connect(address(&me)).await.unwrap();
    let hello = Hello {
        protocol: PROTOCOL_VERSION,
        client: "not noise".to_owned(),
        offer_cutover_review: false,
    };

    write_message(&mut stream, &hello).await.unwrap();
    let mut received = Vec::new();
    let read = timeout(Duration::from_secs(5), stream.read_to_end(&mut received)).await;

    assert!(read.is_ok(), "the daemon kept a plain connection open");
    assert!(received.is_empty(), "{received:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_caller_of_another_wire_version_is_told_the_responders() {
    let (_node, me) = Node::joined().await;
    let stranger = MachineSecret::generate().unwrap();
    let stream = TcpStream::connect(address(&me)).await.unwrap();

    let refused =
        ensemblr_fleet::connect_with_version(stream, &stranger, &me.key, CHANNEL, 2).await;

    assert!(
        matches!(refused, Err(FleetError::Version { theirs: 1, .. })),
        "{refused:?}"
    );
}

/// What a member of the Fleet may do over its connection, which is what the
/// socket's clients may: say hello, then ask.
async fn status_over(
    reader: &mut (impl AsyncRead + Unpin),
    writer: &mut (impl AsyncWrite + Unpin),
) -> ensemblr_protocol::DaemonStatus {
    let hello = Hello {
        protocol: PROTOCOL_VERSION,
        client: "fleet-daemon-test".to_owned(),
        offer_cutover_review: false,
    };
    write_message(writer, &hello).await.unwrap();
    let reply: Option<HelloReply> = read_message(reader).await.unwrap();
    assert!(
        matches!(reply, Some(HelloReply::Welcome { .. })),
        "{reply:?}"
    );
    let frame = ClientFrame {
        id: RequestId(1),
        request: Request::Status,
    };
    write_message(writer, &frame).await.unwrap();
    let answer: Option<ServerFrame> = read_message(reader).await.unwrap();
    match answer {
        Some(ServerFrame::Response {
            outcome: Outcome::Ok(Response::Status { status }),
            ..
        }) => status,
        other => panic!("not a status: {other:?}"),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_member_is_served_and_a_removed_one_is_cut_off_and_refused() {
    let (node, me) = Node::joined().await;
    let secret = MachineSecret::generate().unwrap();
    let mut list = node.client.fleet_view().await.unwrap().list;
    list.members
        .insert(secret.public(), stranger_entry(&secret, me.key));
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
    let ended = timeout(Duration::from_secs(5), reader.read_to_end(&mut rest)).await;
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
    let ((a, _), (b, b_me)) = (Node::joined().await, Node::joined().await);
    introduce(&a, &b).await;

    let (mut stream, answer) = open_tunnel(&a.tunnel(), b_me.key, vec![address(&b_me)]).await;

    assert!(matches!(answer, TunnelAnswer::Open { .. }), "{answer:?}");
    let (mut reader, mut writer) = stream.split();
    let status = status_over(&mut reader, &mut writer).await;
    assert_eq!(status.environment, b_me.environment);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_tunnel_says_why_a_member_isnt_reached() {
    let ((a, _), (b, b_me)) = (Node::joined().await, Node::joined().await);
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
    // Another Machine answers there: its handshake closes on this one.
    assert_eq!(
        other,
        TunnelAnswer::Failed {
            failure: TunnelFailure::NotAdmitted
        }
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn the_tunnel_socket_and_its_directory_are_private_to_the_user() {
    let node = Node::start().await;
    let socket = node.tunnel();

    assert_eq!(std::fs::metadata(&socket).unwrap().mode() & 0o777, 0o600);
    let directory = socket.parent().unwrap();
    assert_eq!(std::fs::metadata(directory).unwrap().mode() & 0o777, 0o700);
}
