//! The HTTP proxy the daemon runs for each sandbox.
//!
//! A sandbox has no network of its own. Its bridge (`concierge-sandbox-init`)
//! forwards every connection to this proxy's Unix socket, and the proxy
//! decides per host and port whether to open the real connection. It speaks
//! only what `HTTPS_PROXY` and `HTTP_PROXY` clients send: `CONNECT host:port`
//! tunnels and absolute-form `http://` requests. The bridge asks for a
//! tunnel to `127.0.0.1` itself for each port the sandbox forwards, and those
//! pass whatever the policy says (ADR 0054). A Connector's host passes on its
//! own port the same way.

use std::future::Future;
use std::io;
use std::net::{IpAddr, Ipv6Addr, SocketAddr};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt, copy_bidirectional};
use tokio::net::{TcpStream, UnixListener, UnixStream, lookup_host};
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
}

/// A running proxy, listening on a Unix socket.
///
/// Dropping it stops the accept loop, ends every open connection and removes
/// the socket file.
#[derive(Debug)]
pub struct Proxy {
    socket: PathBuf,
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
        let config = Config {
            policy,
            forwarded: forwarded.to_vec(),
            connectors: connectors.to_vec(),
            refusal: refusal.into(),
            refused: Refused::default(),
        };
        Self::serve_at_most(socket.into(), config, MAX_CONNECTIONS)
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
            socket,
            acceptor,
            refused,
        })
    }

    /// The path of the Unix socket.
    #[must_use]
    pub fn socket(&self) -> &Path {
        &self.socket
    }

    /// The hosts it refused so far because the policy doesn't list them,
    /// in the order it first refused each, lowercase and at most 16.
    #[must_use]
    pub fn refused_hosts(&self) -> Vec<String> {
        self.refused.hosts()
    }
}

impl Drop for Proxy {
    fn drop(&mut self) {
        self.acceptor.abort();
        remove_socket(&self.socket);
    }
}

fn remove_socket(socket: &Path) {
    match std::fs::remove_file(socket) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => tracing::warn!(%error, "couldn't remove the proxy socket"),
    }
}

/// Accepts connections until aborted, serving at most `limit` at once. The
/// `JoinSet` owns every connection task, so aborting this loop drops it and
/// aborts them too.
async fn accept_loop(listener: UnixListener, config: Arc<Config>, limit: usize) {
    let permits = Arc::new(Semaphore::new(limit));
    let mut connections = JoinSet::new();
    loop {
        tokio::select! {
            accepted = listener.accept() => match accepted {
                Ok((stream, _)) => match Arc::clone(&permits).try_acquire_owned() {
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
async fn serve(mut client: UnixStream, config: Arc<Config>, permit: OwnedSemaphorePermit) {
    if let Err(error) = handle(&mut client, &config).await {
        tracing::debug!(kind = ?error.kind(), "proxy connection ended with an I/O error");
    }
    close(&mut client).await;
    drop(permit);
}

/// Answers a connection beyond the cap with a 503 and closes it.
async fn turn_away(mut client: UnixStream) {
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

async fn close(client: &mut UnixStream) {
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

async fn handle(client: &mut UnixStream, config: &Config) -> io::Result<()> {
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
    client: &mut UnixStream,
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
    client: &mut UnixStream,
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
async fn respond(client: &mut UnixStream, code: u16, reason: &str, body: &str) -> io::Result<()> {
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

enum HeadError {
    TooLarge,
    Timeout,
    /// The client left before it finished the head.
    Closed,
    Io(io::Error),
}

/// Reads up to the blank line that ends the head. Returns the head, blank line
/// included, and whatever followed it in the same reads.
async fn read_head(client: &mut UnixStream) -> Result<(Vec<u8>, Vec<u8>), HeadError> {
    timeout(HEAD_TIMEOUT, read_head_bytes(client))
        .await
        .map_err(|_elapsed| HeadError::Timeout)?
}

async fn read_head_bytes(client: &mut UnixStream) -> Result<(Vec<u8>, Vec<u8>), HeadError> {
    let mut buffer = Vec::with_capacity(1024);
    let mut chunk = [0_u8; 4096];
    loop {
        let read = client.read(&mut chunk).await.map_err(HeadError::Io)?;
        if read == 0 {
            return Err(HeadError::Closed);
        }
        // The terminator may straddle the previous read.
        let from = buffer.len().saturating_sub(3);
        buffer.extend_from_slice(chunk.get(..read).unwrap_or_default());
        if let Some(offset) = find(buffer.get(from..).unwrap_or_default(), b"\r\n\r\n") {
            let end = from + offset + 4;
            if end > MAX_HEAD {
                return Err(HeadError::TooLarge);
            }
            let rest = buffer.split_off(end);
            return Ok((buffer, rest));
        }
        if buffer.len() > MAX_HEAD {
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

fn strip_prefix_ignore_case<'a>(text: &'a str, prefix: &str) -> Option<&'a str> {
    let head = text.get(..prefix.len())?;
    if head.eq_ignore_ascii_case(prefix) {
        text.get(prefix.len()..)
    } else {
        None
    }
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
mod tests {
    use std::net::Ipv4Addr;

    use tokio::net::TcpListener;

    use super::*;

    async fn listener() -> (TcpListener, SocketAddr) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        (listener, address)
    }

    fn resolves_to(addresses: Vec<SocketAddr>) -> std::future::Ready<io::Result<Vec<SocketAddr>>> {
        std::future::ready(Ok(addresses))
    }

    fn is_only_local(result: &Result<TcpStream, ConnectError>) -> bool {
        matches!(result, Err(ConnectError::OnlyLocal))
    }

    #[test]
    fn own_addresses_include_mapped_forms() {
        for text in [
            "127.0.0.1",
            "127.8.9.10",
            "::1",
            "169.254.1.1",
            "fe80::1",
            "0.0.0.0",
            "::",
            "::ffff:127.0.0.1",
            "::ffff:169.254.0.1",
            "::ffff:0.0.0.0",
        ] {
            assert!(is_own_address(text.parse().unwrap()), "{text}");
        }
    }

    #[test]
    fn private_and_public_addresses_are_not_own() {
        for text in [
            "10.0.0.5",
            "172.16.0.1",
            "192.168.1.20",
            "fc00::1",
            "93.184.216.34",
            "2001:db8::1",
            "::ffff:192.168.1.1",
        ] {
            assert!(!is_own_address(text.parse().unwrap()), "{text}");
        }
    }

    #[test]
    fn only_ip_literals_and_localhost_name_this_machine() {
        for host in ["127.0.0.1", "::1", "localhost", "LocalHost", "localhost."] {
            assert!(names_this_machine(host), "{host}");
        }
        for host in ["foo.localhost", "example.com", "localhost.example.com"] {
            assert!(!names_this_machine(host), "{host}");
        }
    }

    #[tokio::test]
    async fn name_resolving_only_to_this_machine_is_refused() {
        let (_server, address) = listener().await;
        let local = vec![
            address,
            SocketAddr::from((Ipv4Addr::UNSPECIFIED, 80)),
            "[::1]:80".parse().unwrap(),
            "[::ffff:127.0.0.1]:80".parse().unwrap(),
        ];
        let result = connect_allowed("rebind.example.com", resolves_to(local)).await;
        assert!(is_only_local(&result));
    }

    #[test]
    fn mixed_resolution_keeps_non_local_addresses_in_order() {
        let resolved: Vec<SocketAddr> = [
            "127.0.0.1:443",
            "10.0.0.7:443",
            "[::1]:443",
            "[2001:db8::1]:443",
            "169.254.9.9:443",
            "192.168.1.2:443",
        ]
        .iter()
        .map(|text| text.parse().unwrap())
        .collect();

        let kept = usable_addresses("nas.example.com", resolved.clone());
        let expected: Vec<SocketAddr> = ["10.0.0.7:443", "[2001:db8::1]:443", "192.168.1.2:443"]
            .iter()
            .map(|text| text.parse().unwrap())
            .collect();
        assert_eq!(kept, expected);

        assert_eq!(usable_addresses("localhost", resolved.clone()), resolved);
    }

    #[tokio::test]
    async fn explicit_ip_literal_keeps_its_loopback_address() {
        let (_server, address) = listener().await;
        let result = connect_allowed("127.0.0.1", resolves_to(vec![address])).await;
        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn localhost_by_name_tries_addresses_in_order_until_one_works() {
        let (_server, address) = listener().await;
        let (closed, closed_address) = listener().await;
        drop(closed);
        let result =
            connect_allowed("Localhost.", resolves_to(vec![closed_address, address])).await;
        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn resolution_failure_is_an_io_error_not_a_refusal() {
        let failing = async { Err(io::Error::other("no such host")) };
        let result = connect_allowed("nope.example.com", failing).await;
        assert!(matches!(result, Err(ConnectError::Io(_))));
    }

    #[tokio::test]
    async fn a_connection_beyond_the_cap_gets_a_503() {
        let directory = tempfile::tempdir().unwrap();
        let socket = directory.path().join("proxy.sock");
        let config = Config {
            policy: NetworkPolicy::Open,
            forwarded: Vec::new(),
            connectors: Vec::new(),
            refusal: String::new(),
            refused: Refused::default(),
        };
        let proxy = Proxy::serve_at_most(socket.clone(), config, 2).unwrap();
        let mut held = Vec::new();
        for _ in 0..2 {
            held.push(UnixStream::connect(&socket).await.unwrap());
        }

        let mut extra = UnixStream::connect(&socket).await.unwrap();
        let mut answer = String::new();
        timeout(Duration::from_secs(5), extra.read_to_string(&mut answer))
            .await
            .unwrap()
            .unwrap();

        assert!(answer.starts_with("HTTP/1.1 503 "), "{answer}");
        assert!(answer.ends_with("Try again shortly.\n"), "{answer}");
        drop((held, proxy));
    }

    #[test]
    fn a_forwarded_port_on_127_0_0_1_passes_any_policy() {
        let empty = NetworkPolicy::Allowlist(Vec::new());
        for policy in [&empty, &NetworkPolicy::Open] {
            assert_eq!(
                judge(policy, &[2587], &[], "127.0.0.1", 2587),
                Verdict::Allowed
            );
        }
    }

    #[test]
    fn other_loopback_ports_and_names_stay_refused_below_home_access() {
        let localhost = NetworkPolicy::Allowlist(vec!["localhost".parse().unwrap()]);
        let empty = NetworkPolicy::Allowlist(Vec::new());

        assert_eq!(
            judge(&empty, &[2587], &[], "127.0.0.1", 2588),
            Verdict::HostRefused
        );
        assert_eq!(
            judge(&empty, &[2587], &[], "localhost", 2587),
            Verdict::HostRefused
        );
        assert_eq!(
            judge(&empty, &[2587], &[], "::1", 2587),
            Verdict::HostRefused
        );
        assert_eq!(
            judge(&empty, &[], &[], "127.0.0.1", 2587),
            Verdict::HostRefused
        );
        assert_eq!(
            judge(&localhost, &[2587], &[], "localhost", 2587),
            Verdict::PortRefused
        );
        assert_eq!(
            judge(&localhost, &[2587], &[], "localhost", 443),
            Verdict::Allowed
        );
    }

    #[test]
    fn a_forwarded_port_on_another_host_is_judged_by_the_policy() {
        let policy = NetworkPolicy::Allowlist(vec!["example.com".parse().unwrap()]);

        assert_eq!(
            judge(&policy, &[2587], &[], "example.com", 2587),
            Verdict::PortRefused
        );
        assert_eq!(
            judge(&policy, &[2587], &[], "10.0.0.1", 2587),
            Verdict::HostRefused
        );
        assert_eq!(
            judge(&NetworkPolicy::Open, &[], &[], "127.0.0.1", 2588),
            Verdict::Allowed
        );
    }

    #[test]
    fn a_connectors_host_passes_on_its_own_port_whatever_the_allowlist_says() {
        let empty = NetworkPolicy::Allowlist(Vec::new());
        let connectors = [("mcp.example.com".parse().unwrap(), 8443)];

        assert_eq!(
            judge(&empty, &[], &connectors, "mcp.example.com", 8443),
            Verdict::Allowed
        );
        assert_eq!(
            judge(&empty, &[], &connectors, "MCP.example.com.", 8443),
            Verdict::Allowed
        );
    }

    #[test]
    fn a_connectors_hosts_other_ports_and_other_hosts_stay_with_the_policy() {
        let empty = NetworkPolicy::Allowlist(Vec::new());
        let listed = NetworkPolicy::Allowlist(vec!["mcp.example.com".parse().unwrap()]);
        let connectors = [("mcp.example.com".parse().unwrap(), 8443)];

        assert_eq!(
            judge(&empty, &[], &connectors, "mcp.example.com", 443),
            Verdict::HostRefused
        );
        assert_eq!(
            judge(&listed, &[], &connectors, "mcp.example.com", 22),
            Verdict::PortRefused
        );
        assert_eq!(
            judge(&listed, &[], &connectors, "mcp.example.com", 443),
            Verdict::Allowed
        );
        assert_eq!(
            judge(&empty, &[], &connectors, "other.example.com", 8443),
            Verdict::HostRefused
        );
        assert_eq!(
            judge(&empty, &[], &connectors, "127.0.0.1", 8443),
            Verdict::HostRefused
        );
    }

    #[tokio::test]
    async fn empty_resolution_is_an_io_error() {
        let result = connect_allowed("empty.example.com", resolves_to(Vec::new())).await;
        assert!(matches!(result, Err(ConnectError::Io(_))));
    }
}
