//! What the Fleet's Done-when tests share (phase 19, D5): daemons in their
//! own temporary places that listen on loopback at port 0, with their keys
//! in memory, and the raw ends of the Fleet's two doors, the TCP port and
//! the tunnel socket. Nothing here reads the user's keyring or folders.
#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use super::PATIENCE;
use std::future::Future;
use std::net::{Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use ensemblr_client::{Client, ClientError, FleetDial};
use ensemblr_core::EnvironmentId;
use ensemblr_core::fleet::{FleetMember, Listen, ListenSetting, MachineKey};
use ensemblr_core::paths::Places;
use ensemblr_core::product::Channel;
use ensemblr_daemon::{Config, Daemon};
use ensemblr_fleet::MachineSecret;
use ensemblr_protocol::frame::{read_message, write_message};
use ensemblr_protocol::handshake::{Hello, HelloReply};
use ensemblr_protocol::{
    ClientFrame, DaemonStatus, Outcome, PROTOCOL_VERSION, Request, RequestId, Response,
    ServerFrame, TunnelAnswer, TunnelRequest, parse_tunnel_line, tunnel_line,
};
use tempfile::TempDir;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::UnixStream;
use tokio::time::{Instant, sleep, timeout};

/// The Channel every test daemon runs as.
pub(crate) const CHANNEL: Channel = Channel::Release;

/// The loopback-only, any-port setting every test Machine listens by.
pub(crate) fn loopback() -> ListenSetting {
    ListenSetting {
        mode: Listen::Addresses(vec![Ipv4Addr::LOCALHOST.into()]),
        port: Some(0),
    }
}

/// A Machine of the Fleet: a daemon of its own, and a client of its socket.
pub(crate) struct Node {
    pub(crate) daemon: Daemon,
    pub(crate) client: Client,
    pub(crate) places: Places,
    _top: TempDir,
}

impl Node {
    /// A daemon that hasn't joined, listening on loopback once it does.
    pub(crate) async fn start() -> Self {
        Self::start_with(|config| config).await
    }

    /// [`Self::start`] with its configuration as `tweak` leaves it.
    pub(crate) async fn start_with(tweak: impl FnOnce(Config) -> Config) -> Self {
        let node = Self::unconfigured_with(tweak).await;
        listen_on_loopback(&node.client).await;
        node
    }

    /// A daemon that hasn't joined and was told nothing about listening.
    pub(crate) async fn unconfigured() -> Self {
        Self::unconfigured_with(|config| config).await
    }

    /// [`Self::unconfigured`] with its configuration as `tweak` leaves it.
    async fn unconfigured_with(tweak: impl FnOnce(Config) -> Config) -> Self {
        let top = tempfile::tempdir().unwrap();
        let places = Places::under(&top.path().join("dirs"));
        let config = Config {
            harnesses: false,
            ..Config::new(places.clone()).without_file_watching()
        };
        let daemon = Daemon::start(tweak(config)).await.unwrap();
        let client = Client::connect(daemon.socket(), "fleet-test")
            .await
            .unwrap();
        Self {
            daemon,
            client,
            places,
            _top: top,
        }
    }

    /// Its tunnel socket: the door of an app on this Machine.
    pub(crate) fn tunnel(&self) -> PathBuf {
        self.places.fleet_tunnel_socket()
    }

    /// The daemon's own view of itself.
    pub(crate) async fn entry(&self) -> FleetMember {
        self.client.fleet_view().await.unwrap().me.unwrap()
    }
}

/// Tells `client`'s daemon to listen on loopback at any port.
pub(crate) async fn listen_on_loopback(client: &Client) {
    client.fleet_set_listen(loopback()).await.unwrap();
}

/// The address a member of these tests listens at.
pub(crate) fn address(member: &FleetMember) -> SocketAddr {
    SocketAddr::new(member.addresses[0], member.port)
}

/// A member entry for a key this test holds the secret of.
pub(crate) fn held_entry(secret: &MachineSecret, added_by: MachineKey) -> FleetMember {
    FleetMember {
        key: secret.public(),
        environment: EnvironmentId::from_uuid(uuid::Uuid::now_v7()),
        name: "a Machine the test holds".to_owned(),
        added_by,
        revision: 1,
        addresses: Vec::new(),
        hostnames: Vec::new(),
        port: 0,
    }
}

/// An app on the Machine whose tunnel socket is `tunnel`, connected to
/// `member` over the Fleet.
pub(crate) async fn app_over_fleet(
    tunnel: &Path,
    member: &FleetMember,
) -> Result<Client, ClientError> {
    let dial = FleetDial {
        tunnel: tunnel.to_owned(),
        member: member.clone(),
    };
    timeout(PATIENCE, Client::dial(Arc::new(dial), "fleet-test app"))
        .await
        .expect("the Fleet route answered in time")
}

/// Polls `check` until it holds, for [`PATIENCE`]; panics naming `what`.
pub(crate) async fn until<F, Fut>(what: &str, mut check: F)
where
    F: FnMut() -> Fut,
    Fut: Future<Output = bool>,
{
    let deadline = Instant::now() + PATIENCE;
    loop {
        if check().await {
            return;
        }
        assert!(Instant::now() < deadline, "{what}: not within {PATIENCE:?}");
        sleep(Duration::from_millis(50)).await;
    }
}

/// Asks `socket` for a tunnel to `key`; the answer and the open stream.
pub(crate) async fn open_tunnel(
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
        let byte = timeout(PATIENCE, stream.read_u8()).await.unwrap().unwrap();
        line.push(byte);
        if byte == b'\n' {
            break;
        }
    }
    (stream, parse_tunnel_line(&line).unwrap())
}

/// `Hello`, then `Status`, over a connection to a daemon of any route.
pub(crate) async fn status_over(
    reader: &mut (impl AsyncRead + Unpin),
    writer: &mut (impl AsyncWrite + Unpin),
) -> DaemonStatus {
    let hello = Hello {
        protocol: PROTOCOL_VERSION,
        client: "fleet-test".to_owned(),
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
