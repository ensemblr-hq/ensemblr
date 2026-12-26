//! The HTTP proxy the daemon runs for each sandbox.
//!
//! A sandbox reaches the network only through this proxy, which decides per
//! host and port whether to open the real connection. On Linux the sandbox
//! has no network of its own: its bridge (`concierge-sandbox-init`) forwards
//! every connection to this proxy's Unix socket. On macOS, where a sandbox
//! shares the machine's network, the proxy listens on a port of this
//! machine's `127.0.0.1`, the only one Seatbelt lets the sandbox connect to
//! (ADR 0055). It speaks only what `HTTPS_PROXY` and `HTTP_PROXY` clients
//! send: `CONNECT host:port` tunnels and absolute-form `http://` requests.
//! The bridge asks for a tunnel to `127.0.0.1` itself for each port the
//! sandbox forwards, and those pass whatever the policy says (ADR 0054). A
//! Connector's host passes on its own port the same way (ADR 0056).

use std::future::Future;
use std::io;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, copy_bidirectional};
use tokio::net::{TcpListener, TcpStream, UnixListener, UnixStream, lookup_host};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use tokio::task::{JoinHandle, JoinSet};
use tokio::time::{sleep, timeout};

use crate::network::{ALLOWLIST_PORTS, HostPattern, NetworkPolicy};

/// The largest request head the proxy reads.
const MAX_HEAD: usize = 64 * 1024;
/// How long a client gets to send its request head.
const HEAD_TIMEOUT: Duration = Duration::from_secs(30);
/// How long the proxy waits for the upstream connection.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(30);
/// The pause after a failed `accept`, so a descriptor shortage can't spin.
const ACCEPT_BACKOFF: Duration = Duration::from_millis(100);
/// The most connections one proxy serves at once. Each holds a socket and,
/// once relayed, an upstream connection of the daemon's; past the cap a
/// sandbox can't run the daemon out of descriptors.
const MAX_CONNECTIONS: usize = 256;
/// The most refused hosts a proxy remembers, for the notice that says
/// which hosts a Task couldn't reach.
const MAX_REFUSED: usize = 16;
/// How long a client turned away at the cap gets to take its answer.
const TURN_AWAY_TIMEOUT: Duration = Duration::from_secs(5);
/// The host a forwarded port is reached on, as the bridge asks for it: this
/// machine's own `127.0.0.1`.
const FORWARDED_HOST: &str = "127.0.0.1";
/// Request headers that describe the client's hop to the proxy, not the
/// request. `Host` is rebuilt from the URL.
const DROPPED_HEADERS: [&str; 5] = [
    "proxy-connection",
    "proxy-authorization",
    "connection",
    "keep-alive",
    "host",
];

/// Why a proxy couldn't start.
#[derive(Debug, thiserror::Error)]
pub enum ProxyError {
    /// The socket couldn't be created. A file already there is an error too.
    #[error("couldn't bind the proxy socket at {}", path.display())]
    Bind {
        /// The socket path.
        path: PathBuf,
        /// What went wrong.
        #[source]
        source: io::Error,
    },
    /// The socket couldn't be restricted to its owner.
    #[error("couldn't restrict the proxy socket at {}", path.display())]
    Permissions {
        /// The socket path.
        path: PathBuf,
        /// What went wrong.
        #[source]
        source: io::Error,
    },
    /// No port on `127.0.0.1` could be listened on.
    #[error("couldn't listen on 127.0.0.1 for the proxy")]
    Listen(#[source] io::Error),
}

/// Where a proxy listens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Endpoint {
    /// A Unix socket, which only its owner may connect to.
    Socket(PathBuf),
    /// A port on this machine's `127.0.0.1`.
    Loopback(SocketAddr),
}

/// A running proxy, listening on a Unix socket or a port on `127.0.0.1`.
///
/// Dropping it stops the accept loop, ends every open connection and removes
/// the socket file, if it has one.
#[derive(Debug)]
pub struct Proxy {
    endpoint: Endpoint,
    acceptor: JoinHandle<()>,
    refused: Refused,
}

struct Config {
    policy: NetworkPolicy,
    /// The ports on [`FORWARDED_HOST`] that pass whatever `policy` says.
    forwarded: Vec<u16>,
    /// The hosts that pass on one port each whatever `policy` says.
    connectors: Vec<(HostPattern, u16)>,
    refusal: String,
    refused: Refused,
}

/// The hosts a proxy refused, each once, the first [`MAX_REFUSED`] of them.
#[derive(Debug, Clone, Default)]
struct Refused(Arc<Mutex<Vec<String>>>);

impl Refused {
    fn add(&self, host: &str) {
        let host = host.trim_end_matches('.').to_ascii_lowercase();
        let mut hosts = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if hosts.len() < MAX_REFUSED && !hosts.contains(&host) {
            hosts.push(host);
        }
    }

    fn hosts(&self) -> Vec<String> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl Proxy {
    /// Binds `socket` and starts serving on the current Tokio runtime.
    ///
    /// Requests for hosts `policy` doesn't allow get a 403 whose body ends
    /// with `refusal`; requests for a port it doesn't allow get a 403 that
    /// names the port. A port in `forwarded` on `127.0.0.1` passes whatever
    /// `policy` says, and so does a host in `connectors` on its port. A
    /// connection beyond the proxy's cap gets a 503. A file already at
    /// `socket` is an error and is left alone.
    ///
    /// # Errors
    ///
    /// Fails when the socket can't be bound or restricted to mode 0600.
    #[expect(
        clippy::unused_async,
        clippy::unused_async_trait_impl,
        reason = "async keeps the contract that a Tokio runtime is running, which it spawns on"
    )]
    pub async fn start(
        socket: impl Into<PathBuf>,
        policy: NetworkPolicy,
        forwarded: &[u16],
        connectors: &[(HostPattern, u16)],
        refusal: impl Into<String>,
    ) -> Result<Self, ProxyError> {
        let config = Config::new(policy, forwarded, connectors, refusal.into());
        Self::serve_at_most(socket.into(), config, MAX_CONNECTIONS)
    }

    /// Like [`Proxy::start`], listening on a port of this machine's
    /// `127.0.0.1` that the system picks, which [`Proxy::endpoint`] names.
    /// Any process on this machine can connect to it; it reaches nothing
    /// for them that they can't reach themselves.
    ///
    /// # Errors
    ///
    /// Fails when no port can be listened on.
    pub async fn start_on_loopback(
        policy: NetworkPolicy,
        forwarded: &[u16],
        connectors: &[(HostPattern, u16)],
        refusal: impl Into<String>,
    ) -> Result<Self, ProxyError> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
            .await
            .map_err(ProxyError::Listen)?;
        let address = listener.local_addr().map_err(ProxyError::Listen)?;
        let config = Config::new(policy, forwarded, connectors, refusal.into());
        let refused = config.refused.clone();
        let acceptor = tokio::spawn(accept_loop(listener, Arc::new(config), MAX_CONNECTIONS));
        Ok(Self {
            endpoint: Endpoint::Loopback(address),
            acceptor,
            refused,
        })
    }

    /// [`Proxy::start`] with `limit` connections at once.
    fn serve_at_most(socket: PathBuf, config: Config, limit: usize) -> Result<Self, ProxyError> {
        let listener = UnixListener::bind(&socket).map_err(|source| ProxyError::Bind {
            path: socket.clone(),
            source,
        })?;
        if let Err(source) =
            std::fs::set_permissions(&socket, std::fs::Permissions::from_mode(0o600))
        {
            remove_socket(&socket);
            return Err(ProxyError::Permissions {
                path: socket,
                source,
            });
        }
        let refused = config.refused.clone();
        let acceptor = tokio::spawn(accept_loop(listener, Arc::new(config), limit));
        Ok(Self {
            endpoint: Endpoint::Socket(socket),
            acceptor,
            refused,
        })
    }

    /// Where it listens.
    #[must_use]
    pub const fn endpoint(&self) -> &Endpoint {
        &self.endpoint
    }

    /// The path of its Unix socket, if it listens on one.
    #[must_use]
    pub fn socket(&self) -> Option<&Path> {
        match &self.endpoint {
            Endpoint::Socket(socket) => Some(socket),
            Endpoint::Loopback(_) => None,
        }
    }

    /// The hosts it refused so far because the policy doesn't list them,
    /// in the order it first refused each, lowercase and at most 16.
    #[must_use]
    pub fn refused_hosts(&self) -> Vec<String> {
        self.refused.hosts()
    }
}

impl Config {
    fn new(
        policy: NetworkPolicy,
        forwarded: &[u16],
        connectors: &[(HostPattern, u16)],
        refusal: String,
    ) -> Self {
        Self {
            policy,
            forwarded: forwarded.to_vec(),
            connectors: connectors.to_vec(),
            refusal,
            refused: Refused::default(),
        }
    }
}

impl Drop for Proxy {
    fn drop(&mut self) {
        self.acceptor.abort();
        if let Endpoint::Socket(socket) = &self.endpoint {
            remove_socket(socket);
        }
    }
}

fn remove_socket(socket: &Path) {
    match std::fs::remove_file(socket) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => tracing::warn!(%error, "couldn't remove the proxy socket"),
    }
}

/// A client's connection: from the bridge's Unix socket, or from
/// `127.0.0.1`.
trait Client: AsyncRead + AsyncWrite + Unpin + Send + 'static {}

impl<T: AsyncRead + AsyncWrite + Unpin + Send + 'static> Client for T {}

/// What a proxy listens with.
trait Listen: Send + 'static {
    /// What a connection comes in as.
    type Connection: Client;

    /// The next connection.
    fn next(&self) -> impl Future<Output = io::Result<Self::Connection>> + Send;
}

impl Listen for UnixListener {
    type Connection = UnixStream;

    async fn next(&self) -> io::Result<UnixStream> {
        self.accept().await.map(|(stream, _)| stream)
    }
}

impl Listen for TcpListener {
    type Connection = TcpStream;

    async fn next(&self) -> io::Result<TcpStream> {
        self.accept().await.map(|(stream, _)| stream)
    }
}

/// Accepts connections until aborted, serving at most `limit` at once. The
/// `JoinSet` owns every connection task, so aborting this loop drops it and
/// aborts them too.
async fn accept_loop(listener: impl Listen, config: Arc<Config>, limit: usize) {
    let permits = Arc::new(Semaphore::new(limit));
    let mut connections = JoinSet::new();
    loop {
        tokio::select! {
            accepted = listener.next() => match accepted {
                Ok(stream) => match Arc::clone(&permits).try_acquire_owned() {
                    Ok(permit) => {
                        connections.spawn(serve(stream, Arc::clone(&config), permit));
                    }
                    Err(_) => {
                        connections.spawn(turn_away(stream));
                    }
                },
                Err(error) => {
                    tracing::warn!(%error, "proxy couldn't accept a connection");
                    sleep(ACCEPT_BACKOFF).await;
                }
            },
            Some(_) = connections.join_next() => {}
        }
    }
}

/// Serves one connection, holding its `permit` until it ends.
async fn serve(mut client: impl Client, config: Arc<Config>, permit: OwnedSemaphorePermit) {
    if let Err(error) = handle(&mut client, &config).await {
        tracing::debug!(kind = ?error.kind(), "proxy connection ended with an I/O error");
    }
    close(&mut client).await;
    drop(permit);
}

/// Answers a connection beyond the cap with a 503 and closes it.
async fn turn_away(mut client: impl Client) {
    tracing::debug!("proxy is at its connection cap");
    let answer = respond(
        &mut client,
        503,
        "Service Unavailable",
        "Concierge's sandbox has too many connections open. Try again shortly.\n",
    );
    if let Ok(Err(error)) = timeout(TURN_AWAY_TIMEOUT, answer).await {
        tracing::debug!(kind = ?error.kind(), "proxy couldn't turn a client away");
    }
    close(&mut client).await;
}

async fn close(client: &mut impl Client) {
    if let Err(error) = client.shutdown().await {
        tracing::debug!(kind = ?error.kind(), "proxy couldn't close a client connection");
    }
}

/// Where a request wants to go, and how.
enum Target {
    /// `CONNECT host:port`.
    Tunnel { host: String, port: u16 },
    /// An absolute-form `http://` request, with its origin-form path.
    Forward {
        host: String,
        port: u16,
        path: String,
    },
}

impl Target {
    fn destination(&self) -> (&str, u16) {
        match self {
            Self::Tunnel { host, port } | Self::Forward { host, port, .. } => (host, *port),
        }
    }
}

/// What the proxy makes of a request for a host and port.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Verdict {
    /// The request goes through.
    Allowed,
    /// The policy doesn't reach the host.
    HostRefused,
    /// The policy reaches the host, but not on that port.
    PortRefused,
}

/// Judges a request for `port` on `host` by `policy`. A port in `forwarded`
/// on [`FORWARDED_HOST`] passes whatever the policy says, since the user
/// forwarded it for an MCP server; by another name, such as `localhost`, the
/// same port is judged like any other. A host in `connectors` passes on its
/// own port, which the user allowed a Connector; its other ports go to the
/// policy.
fn judge(
    policy: &NetworkPolicy,
    forwarded: &[u16],
    connectors: &[(HostPattern, u16)],
    host: &str,
    port: u16,
) -> Verdict {
    let connector = connectors
        .iter()
        .any(|(pattern, allowed)| *allowed == port && pattern.matches(host));
    if (host == FORWARDED_HOST && forwarded.contains(&port)) || connector {
        Verdict::Allowed
    } else if !policy.allows(host) {
        Verdict::HostRefused
    } else if !policy.allows_port(port) {
        Verdict::PortRefused
    } else {
        Verdict::Allowed
    }
}

async fn handle(client: &mut impl Client, config: &Config) -> io::Result<()> {
    let (head, rest) = match read_head(client).await {
        Ok(read) => read,
        Err(HeadError::TooLarge) => {
            return respond(
                client,
                400,
                "Bad Request",
                "The request head is too large.\n",
            )
            .await;
        }
        Err(HeadError::Timeout) => {
            return respond(
                client,
                408,
                "Request Timeout",
                "The request head took too long.\n",
            )
            .await;
        }
        Err(HeadError::Closed) => return Ok(()),
        Err(HeadError::Io(error)) => return Err(error),
    };
    let routed = parse_head(&head).and_then(|request| {
        let target = classify(&request)?;
        Ok((request, target))
    });
    match routed {
        Ok((request, target)) => relay(client, config, &request, &target, &rest).await,
        Err(BadRequest(reason)) => {
            respond(client, 400, "Bad Request", &format!("{reason}\n")).await
        }
    }
}

/// Checks the policy, opens the upstream connection and passes bytes both ways
/// until one side closes. `rest` is what the client sent after its head.
async fn relay(
    client: &mut impl Client,
    config: &Config,
    request: &Head<'_>,
    target: &Target,
    rest: &[u8],
) -> io::Result<()> {
    let (host, port) = target.destination();
    let verdict = judge(
        &config.policy,
        &config.forwarded,
        &config.connectors,
        host,
        port,
    );
    tracing::debug!(host, port, ?verdict, "proxy request");
    match verdict {
        Verdict::Allowed => {}
        Verdict::HostRefused => {
            config.refused.add(host);
            let body = format!(
                "Concierge's sandbox didn't let this Task reach {host}. {}\n",
                config.refusal
            );
            return respond(client, 403, "Forbidden", &body).await;
        }
        Verdict::PortRefused => {
            let [http, https] = ALLOWLIST_PORTS;
            let body = format!(
                "Concierge's sandbox didn't let this Task reach port {port} on {host}. \
                 At this Task's Access level only ports {http} and {https} are open.\n"
            );
            return respond(client, 403, "Forbidden", &body).await;
        }
    }
    let Some(mut upstream) = open_upstream(client, config, host, port).await? else {
        return Ok(());
    };
    match target {
        Target::Tunnel { .. } => {
            client
                .write_all(b"HTTP/1.1 200 Connection Established\r\n\r\n")
                .await?;
        }
        Target::Forward { host, port, path } => {
            upstream
                .write_all(&forward_head(request, host, *port, path))
                .await?;
        }
    }
    upstream.write_all(rest).await?;
    copy_bidirectional(client, &mut upstream).await?;
    Ok(())
}

/// Opens the upstream connection, or answers the client with why it can't.
async fn open_upstream(
    client: &mut impl Client,
    config: &Config,
    host: &str,
    port: u16,
) -> io::Result<Option<TcpStream>> {
    match connect(&config.policy, host, port).await {
        Ok(upstream) => Ok(Some(upstream)),
        Err(ConnectError::OnlyLocal) => {
            let body = format!(
                "Concierge's sandbox didn't let this Task reach {host}: \
                 it resolves only to this machine's own addresses.\n"
            );
            respond(client, 403, "Forbidden", &body).await?;
            Ok(None)
        }
        Err(ConnectError::Io(error)) => {
            let body = format!("Concierge's sandbox couldn't reach {host}:{port}: {error}\n");
            respond(client, 502, "Bad Gateway", &body).await?;
            Ok(None)
        }
    }
}

enum ConnectError {
    /// Every address the name resolves to belongs to this machine.
    OnlyLocal,
    /// Reading failed.
    Io(io::Error),
}

/// Connects within [`CONNECT_TIMEOUT`], resolution included. `Open` goes
/// wherever the name leads. An allowlist names hosts, so a name must not lead
/// back to this machine unless the entry asked for it (see [`connect_allowed`]).
async fn connect(policy: &NetworkPolicy, host: &str, port: u16) -> Result<TcpStream, ConnectError> {
    let attempt = async {
        match policy {
            NetworkPolicy::Open => TcpStream::connect((host, port))
                .await
                .map_err(ConnectError::Io),
            NetworkPolicy::Allowlist(_) => connect_allowed(host, resolve(host, port)).await,
        }
    };
    timeout(CONNECT_TIMEOUT, attempt)
        .await
        .unwrap_or_else(|_elapsed| {
            Err(ConnectError::Io(io::Error::new(
                io::ErrorKind::TimedOut,
                format!("no answer after {} s", CONNECT_TIMEOUT.as_secs()),
            )))
        })
}

async fn resolve(host: &str, port: u16) -> io::Result<Vec<SocketAddr>> {
    Ok(lookup_host((host, port)).await?.collect())
}

/// Tries the addresses `resolution` yields, in order, without those of this
/// machine: loopback, link-local and unspecified, IPv4-mapped forms included.
/// That stops an allowlisted name from pointing at the daemon's own services
/// (DNS rebinding). An IP literal or `localhost` is the user's explicit choice
/// and keeps every address. Private ranges stay: a NAS is a fair entry.
async fn connect_allowed(
    host: &str,
    resolution: impl Future<Output = io::Result<Vec<SocketAddr>>>,
) -> Result<TcpStream, ConnectError> {
    let resolved = resolution.await.map_err(ConnectError::Io)?;
    if resolved.is_empty() {
        return Err(ConnectError::Io(io::Error::new(
            io::ErrorKind::NotFound,
            "the name has no addresses",
        )));
    }
    let candidates = usable_addresses(host, resolved);
    if candidates.is_empty() {
        return Err(ConnectError::OnlyLocal);
    }
    let mut failure = io::Error::from(io::ErrorKind::NotFound);
    for address in candidates {
        match TcpStream::connect(address).await {
            Ok(stream) => return Ok(stream),
            Err(error) => failure = error,
        }
    }
    Err(ConnectError::Io(failure))
}

/// The addresses worth trying for `host`, in the order they came.
fn usable_addresses(host: &str, resolved: Vec<SocketAddr>) -> Vec<SocketAddr> {
    let may_be_local = names_this_machine(host);
    resolved
        .into_iter()
        .filter(|address| may_be_local || !is_own_address(address.ip()))
        .collect()
}

/// Whether the entry that allowed `host` asked for this machine by name.
fn names_this_machine(host: &str) -> bool {
    host.parse::<IpAddr>().is_ok() || host.trim_end_matches('.').eq_ignore_ascii_case("localhost")
}

fn is_own_address(address: IpAddr) -> bool {
    match address.to_canonical() {
        IpAddr::V4(v4) => v4.is_loopback() || v4.is_link_local() || v4.is_unspecified(),
        IpAddr::V6(v6) => v6.is_loopback() || v6.is_unicast_link_local() || v6.is_unspecified(),
    }
}

/// Answers with a plain-text body and asks the client to close.
async fn respond(client: &mut impl Client, code: u16, reason: &str, body: &str) -> io::Result<()> {
    let response = format!(
        "HTTP/1.1 {code} {reason}\r\n\
         Content-Type: text/plain; charset=utf-8\r\n\
         Content-Length: {}\r\n\
         Connection: close\r\n\
         \r\n\
         {body}",
        body.len()
    );
    client.write_all(response.as_bytes()).await
}

/// Why a request head couldn't be read.
#[derive(Debug)]
pub enum HeadError {
    /// The head passed the size limit before its blank line.
    TooLarge,
    /// The client didn't finish the head in time.
    Timeout,
    /// The client left before it finished the head.
    Closed,
    Io(io::Error),
}

/// Reads `client` up to the blank line that ends the head. Returns the head,
/// blank line included, and whatever followed it in the same reads.
///
/// # Errors
///
/// A [`HeadError`] when the head is too large or late, or the client can't be
/// read.
async fn read_head(client: &mut impl Client) -> Result<(Vec<u8>, Vec<u8>), HeadError> {
    timeout(HEAD_TIMEOUT, read_head_bytes(client, MAX_HEAD))
        .await
        .map_err(|_elapsed| HeadError::Timeout)?
}

/// Reads `reader` up to the blank line that ends an HTTP request head. Returns
/// the head, blank line included, and whatever followed it in the same reads.
///
/// Each read is searched from three bytes before it, as the terminator may
/// straddle the previous one.
///
/// # Errors
///
/// [`HeadError::TooLarge`] when the head is over `limit` bytes,
/// [`HeadError::Closed`] when the client ends first and [`HeadError::Io`] when
/// reading fails; never [`HeadError::Timeout`].
pub async fn read_head_bytes(
    reader: &mut (impl AsyncRead + Unpin),
    limit: usize,
) -> Result<(Vec<u8>, Vec<u8>), HeadError> {
    let mut buffer = Vec::with_capacity(1024);
    let mut chunk = [0_u8; 4096];
    loop {
        let read = reader.read(&mut chunk).await.map_err(HeadError::Io)?;
        if read == 0 {
            return Err(HeadError::Closed);
        }
        let from = buffer.len().saturating_sub(3);
        buffer.extend_from_slice(chunk.get(..read).unwrap_or_default());
        if let Some(offset) = find(buffer.get(from..).unwrap_or_default(), b"\r\n\r\n") {
            let end = from + offset + 4;
            if end > limit {
                return Err(HeadError::TooLarge);
            }
            let rest = buffer.split_off(end);
            return Ok((buffer, rest));
        }
        if buffer.len() > limit {
            return Err(HeadError::TooLarge);
        }
    }
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

/// Why a request head can't be served. The text goes to the client.
struct BadRequest(&'static str);

/// A parsed request head. Header lines stay raw bytes so a forwarded request
/// keeps them as they came.
struct Head<'a> {
    method: &'a str,
    target: &'a str,
    version: &'a str,
    headers: Vec<&'a [u8]>,
}

fn parse_head(head: &[u8]) -> Result<Head<'_>, BadRequest> {
    let text = head.strip_suffix(b"\r\n\r\n").unwrap_or(head);
    let mut lines = text
        .split(|byte| *byte == b'\n')
        .map(|line| line.strip_suffix(b"\r").unwrap_or(line));
    let request_line = lines.next().unwrap_or_default();
    let request_line = std::str::from_utf8(request_line)
        .ok()
        .filter(|line| !line.chars().any(|c| c.is_ascii_control()))
        .ok_or(BadRequest("The request line isn't valid."))?;
    let mut parts = request_line.split(' ');
    let (Some(method), Some(target), Some(version), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err(BadRequest("The request line isn't valid."));
    };
    if method.is_empty() || target.is_empty() || !version.starts_with("HTTP/1.") {
        return Err(BadRequest("The request line isn't valid."));
    }
    let headers: Vec<&[u8]> = lines.collect();
    let well_formed = headers
        .iter()
        .all(|line| is_continuation(line) || line.contains(&b':'));
    if !well_formed {
        return Err(BadRequest("A header line isn't valid."));
    }
    Ok(Head {
        method,
        target,
        version,
        headers,
    })
}

/// Decides where a request goes. Only `CONNECT` and absolute-form `http://`
/// targets are proxy requests.
fn classify(request: &Head<'_>) -> Result<Target, BadRequest> {
    const NOT_A_PROXY_REQUEST: BadRequest =
        BadRequest("This is a proxy: send CONNECT host:port or an absolute http:// URL.");
    if request.method.eq_ignore_ascii_case("CONNECT") {
        let (host, port) = parse_authority(request.target, None)
            .ok_or(BadRequest("The CONNECT target isn't host:port."))?;
        return Ok(Target::Tunnel { host, port });
    }
    let rest = strip_prefix_ignore_case(request.target, "http://").ok_or(NOT_A_PROXY_REQUEST)?;
    let split = rest.find(['/', '?']).unwrap_or(rest.len());
    let (authority, tail) = rest.split_at(split);
    let (host, port) =
        parse_authority(authority, Some(80)).ok_or(BadRequest("The URL's host isn't valid."))?;
    let path = if tail.starts_with('/') {
        tail.to_owned()
    } else {
        format!("/{tail}")
    };
    Ok(Target::Forward { host, port, path })
}

/// `text` past `prefix`, matched without regard to ASCII case.
fn strip_prefix_ignore_case<'a>(text: &'a str, prefix: &str) -> Option<&'a str> {
    text.split_at_checked(prefix.len())
        .and_then(|(head, tail)| head.eq_ignore_ascii_case(prefix).then_some(tail))
}

/// Splits `host:port` or `[v6]:port`. Without a port, `default_port` applies.
/// The host comes back without brackets.
fn parse_authority(text: &str, default_port: Option<u16>) -> Option<(String, u16)> {
    let (host, port) = if let Some(inner) = text.strip_prefix('[') {
        let (host, after) = inner.split_once(']')?;
        host.parse::<Ipv6Addr>().ok()?;
        (host, after.strip_prefix(':'))
    } else {
        let (host, port) = match text.rsplit_once(':') {
            Some((host, port)) => (host, Some(port)),
            None => (text, None),
        };
        if !is_plain_host(host) {
            return None;
        }
        (host, port)
    };
    let port = match port {
        Some(digits) => parse_port(digits)?,
        None if text.ends_with(']') || !text.contains(':') => default_port?,
        None => return None,
    };
    Some((host.to_owned(), port))
}

fn parse_port(digits: &str) -> Option<u16> {
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok().filter(|port| *port != 0)
}

/// A host the proxy hands to the resolver: no separators, userinfo or
/// whitespace that could make it mean something else to the next parser.
fn is_plain_host(host: &str) -> bool {
    !host.is_empty()
        && !host.chars().any(|c| {
            c.is_whitespace()
                || c.is_control()
                || matches!(c, '/' | '\\' | '@' | '?' | '#' | ':' | '[' | ']')
        })
}

/// Rebuilds the request head for the origin: origin-form request line, the
/// client's headers minus the hop-by-hop ones, a `Host` from the URL and
/// `Connection: close`.
fn forward_head(request: &Head<'_>, host: &str, port: u16, path: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(512);
    out.extend_from_slice(format!("{} {path} {}\r\n", request.method, request.version).as_bytes());
    out.extend_from_slice(format!("Host: {}\r\n", host_header(host, port)).as_bytes());
    let mut dropping = false;
    for line in &request.headers {
        // A folded line continues the header before it.
        if !is_continuation(line) {
            dropping = is_dropped(line);
        }
        if !dropping {
            out.extend_from_slice(line);
            out.extend_from_slice(b"\r\n");
        }
    }
    out.extend_from_slice(b"Connection: close\r\n\r\n");
    out
}

fn host_header(host: &str, port: u16) -> String {
    let host = if host.contains(':') {
        format!("[{host}]")
    } else {
        host.to_owned()
    };
    if port == 80 {
        host
    } else {
        format!("{host}:{port}")
    }
}

fn is_continuation(line: &[u8]) -> bool {
    matches!(line.first(), Some(b' ' | b'\t'))
}

fn is_dropped(line: &[u8]) -> bool {
    let name = line.split(|byte| *byte == b':').next().unwrap_or_default();
    let name = name.trim_ascii();
    DROPPED_HEADERS
        .iter()
        .any(|dropped| name.eq_ignore_ascii_case(dropped.as_bytes()))
}

#[cfg(test)]
mod tests;
