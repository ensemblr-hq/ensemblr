//! `fleet.sock` (ADR 0195): the app names a member, the daemon dials it, runs
//! the Noise initiator with its key and copies bytes both ways.
//!
//! The socket is the app's own Environment's, so it is the daemon's own
//! door: private to the user like the daemon's socket, and every peer is
//! checked to be the same user before it is read. The app never holds the
//! Machine's key; it sends one [`TunnelRequest`] line, reads one
//! [`TunnelAnswer`] line, and from then on runs ADR 0105's `Hello` through
//! bytes the daemon doesn't read.
//!
//! The first address that answers is used (ADR 0195, D8): the candidates are
//! tried 250 ms apart, a candidate that answers for another Machine or
//! refuses this one moves on to the next at once, and the first handshake
//! that completes wins, as RFC 8305 does for connections.

use std::fmt;
use std::net::SocketAddr;
use std::pin::pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use ensemblr_core::fleet::{FleetMember, MachineKey};
use ensemblr_core::product::Channel;
use ensemblr_fleet::{FleetError, FleetStream, MachineSecret};
use ensemblr_protocol::{
    TUNNEL_LINE_MAX, TunnelAnswer, TunnelFailure, TunnelRequest, parse_tunnel_line, tunnel_line,
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpStream, UnixListener, UnixStream, lookup_host};
use tokio::task::JoinSet;
use tokio::time::{Instant, sleep, timeout};

use crate::shared::{Shared, StartError};
use crate::socket;

/// How far apart candidates start.
const STAGGER: Duration = Duration::from_millis(250);

/// How long a member gets to answer, all candidates together.
const DIAL_DEADLINE: Duration = Duration::from_secs(10);

/// How long the app gets to send its one line.
const LINE_WAIT: Duration = Duration::from_secs(10);

/// Binds `fleet.sock`, beside the daemon's socket.
pub(super) fn bind(shared: &Shared) -> Result<UnixListener, StartError> {
    socket::listen_beside(&shared.config.places.fleet_tunnel_socket())
}

/// Accepts the app's requests until aborted; each tunnel runs in this task's
/// own set, so ending the listener ends the tunnels. A process an agent
/// started is closed without an answer (ADR 0237): the tunnel copies bytes
/// it doesn't read, so the member's daemon couldn't tell it from the app.
pub(super) async fn run(shared: Arc<Shared>, listener: UnixListener) {
    let mut tunnels = JoinSet::new();
    loop {
        tokio::select! {
            accepted = listener.accept() => match accepted {
                Ok((stream, _)) => {
                    if !socket::is_same_user(&stream) {
                        tracing::warn!("refused a connection to the Fleet's tunnel socket from another user");
                        continue;
                    }
                    tunnels.spawn(admit(Arc::clone(&shared), stream));
                }
                Err(error) => {
                    tracing::warn!(%error, "couldn't accept a connection on the Fleet's tunnel socket");
                    sleep(Duration::from_millis(100)).await;
                }
            },
            Some(_) = tunnels.join_next(), if !tunnels.is_empty() => {}
        }
    }
}

/// Serves `stream` as a tunnel unless an agent started its process, which
/// is closed without an answer (ADR 0237). The environment is read here, in
/// the tunnel's own task, so a stuck client never holds up the accept loop.
///
/// # Arguments
///
/// * `shared` - The daemon.
/// * `stream` - The client's connection to `fleet.sock`.
async fn admit(shared: Arc<Shared>, stream: UnixStream) {
    let pid = stream
        .peer_cred()
        .ok()
        .and_then(|credentials| credentials.pid());
    if let Some(agent) = crate::agent_mark::agent_of(&shared, pid).await {
        tracing::warn!(%agent, "turned away a process an agent started from the Fleet's tunnel socket");
        return;
    }
    serve(shared, stream).await;
}

/// One tunnel: the request, the dial, the answer, then the bytes.
async fn serve(shared: Arc<Shared>, mut stream: UnixStream) {
    let request = match timeout(LINE_WAIT, read_request(&mut stream)).await {
        Ok(Ok(request)) => request,
        Ok(Err(error)) => {
            tracing::debug!(%error, "a tunnel request didn't read");
            return;
        }
        Err(_) => {
            tracing::debug!("a tunnel request never came");
            return;
        }
    };
    let Some(secret) = shared.fleet.secret() else {
        answer(
            &mut stream,
            &TunnelAnswer::Failed {
                failure: TunnelFailure::NotJoined,
            },
        )
        .await;
        return;
    };
    match dial(&secret, shared.config.product.channel, &request).await {
        Ok((remote, via)) => {
            if answer(&mut stream, &TunnelAnswer::Open { via }).await {
                relay(stream, remote).await;
            }
        }
        Err(failure) => {
            tracing::debug!(%failure, "a tunnel didn't open");
            answer(&mut stream, &TunnelAnswer::Failed { failure }).await;
        }
    }
}

/// Reads the app's one line, byte by byte so nothing past it is taken: what
/// follows the answer is the app's own, for the member.
async fn read_request(stream: &mut UnixStream) -> std::io::Result<TunnelRequest> {
    let mut line = Vec::new();
    loop {
        let byte = stream.read_u8().await?;
        line.push(byte);
        if byte == b'\n' {
            break;
        }
        if line.len() > TUNNEL_LINE_MAX {
            return Err(std::io::Error::other("the tunnel request is too long"));
        }
    }
    let request: TunnelRequest = parse_tunnel_line(&line)
        .map_err(|error| std::io::Error::other(format!("not a tunnel request: {error}")))?;
    if request.is_tunnel() {
        Ok(request)
    } else {
        Err(std::io::Error::other("not this tunnel's version"))
    }
}

/// Writes the answer line; whether it went.
async fn answer(stream: &mut UnixStream, answer: &TunnelAnswer) -> bool {
    let written = async {
        let line = tunnel_line(answer).map_err(std::io::Error::other)?;
        stream.write_all(&line).await?;
        stream.flush().await
    };
    match written.await {
        Ok(()) => true,
        Err(error) => {
            tracing::debug!(%error, "couldn't answer a tunnel request");
            false
        }
    }
}

/// Copies bytes both ways until either side ends.
async fn relay(local: UnixStream, remote: FleetStream<TcpStream>) {
    let (mut local_read, mut local_write) = local.into_split();
    let (mut remote_read, mut remote_write) = remote.into_split();
    tokio::select! {
        _ = tokio::io::copy(&mut local_read, &mut remote_write) => {}
        _ = tokio::io::copy(&mut remote_read, &mut local_write) => {}
    }
}

/// Where to try: an address with its port, or a name to resolve.
#[derive(Debug, Clone)]
enum Candidate {
    Address(SocketAddr),
    Host(String, u16),
}

impl fmt::Display for Candidate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Address(address) => write!(f, "{address}"),
            Self::Host(host, port) => write!(f, "{host}:{port}"),
        }
    }
}

/// How one candidate went.
enum Attempt {
    Connected(FleetStream<TcpStream>, String),
    /// It answered and closed on this Machine, or for another Machine.
    Refused,
    /// Nothing answered, or what did hung up mid-way.
    Unreachable(String),
    Version {
        ours: u16,
        theirs: u16,
    },
}

/// What a member's entry gives a dial: its addresses at its port, then its
/// hostnames.
pub(super) fn request_for(member: &FleetMember) -> TunnelRequest {
    TunnelRequest::new(
        member.key,
        member
            .addresses
            .iter()
            .map(|address| SocketAddr::new(*address, member.port))
            .collect(),
        member
            .hostnames
            .iter()
            .map(|host| (host.clone(), member.port))
            .collect(),
    )
}

/// Dials the member `request` names and completes the Noise handshake with
/// `secret` → the stream and where it came through.
pub(super) async fn dial(
    secret: &Arc<MachineSecret>,
    channel: Channel,
    request: &TunnelRequest,
) -> Result<(FleetStream<TcpStream>, String), TunnelFailure> {
    let candidates: Vec<Candidate> = request
        .addresses
        .iter()
        .map(|address| Candidate::Address(*address))
        .chain(
            request
                .hostnames
                .iter()
                .map(|(host, port)| Candidate::Host(host.clone(), *port)),
        )
        .collect();
    let connected = Arc::new(AtomicBool::new(false));
    let mut attempts = JoinSet::new();
    let mut next = 0;
    let mut refused = false;
    // The first version mismatch: it comes before authentication, so another
    // address may still reach the intended Machine.
    let mut mismatch = None;
    let mut tried = Vec::new();
    let launch = |attempts: &mut JoinSet<Attempt>, next: &mut usize| {
        let Some(candidate) = candidates.get(*next) else {
            return;
        };
        *next += 1;
        attempts.spawn(attempt(
            Arc::clone(secret),
            request.key,
            channel,
            candidate.clone(),
            Arc::clone(&connected),
        ));
    };
    let deadline = Instant::now() + DIAL_DEADLINE;
    let mut stagger = pin!(sleep(STAGGER));
    launch(&mut attempts, &mut next);
    loop {
        if attempts.is_empty() && next >= candidates.len() {
            break;
        }
        tokio::select! {
            Some(done) = attempts.join_next(), if !attempts.is_empty() => {
                match done {
                    Ok(Attempt::Connected(stream, via)) => return Ok((stream, via)),
                    Ok(Attempt::Version { ours, theirs }) => {
                        mismatch.get_or_insert((ours, theirs));
                    }
                    Ok(Attempt::Refused) => refused = true,
                    Ok(Attempt::Unreachable(what)) => tried.push(what),
                    Err(error) => tracing::debug!(%error, "a dial attempt failed to finish"),
                }
                // One that ended gives way to the next at once.
                launch(&mut attempts, &mut next);
                stagger.as_mut().reset(Instant::now() + STAGGER);
            }
            () = &mut stagger, if next < candidates.len() => {
                launch(&mut attempts, &mut next);
                stagger.as_mut().reset(Instant::now() + STAGGER);
            }
            () = tokio::time::sleep_until(deadline) => {
                if let Some((ours, theirs)) = mismatch {
                    return Err(TunnelFailure::FleetVersion { ours, theirs });
                }
                return Err(if connected.load(Ordering::Relaxed) {
                    TunnelFailure::Timeout
                } else {
                    TunnelFailure::Unreachable {
                        tried: candidates.iter().map(ToString::to_string).collect(),
                    }
                });
            }
        }
    }
    if let Some((ours, theirs)) = mismatch {
        return Err(TunnelFailure::FleetVersion { ours, theirs });
    }
    Err(if refused {
        TunnelFailure::NotAdmitted
    } else {
        TunnelFailure::Unreachable { tried }
    })
}

/// One candidate: resolve it if it is a name, connect, and handshake.
async fn attempt(
    secret: Arc<MachineSecret>,
    key: MachineKey,
    channel: Channel,
    candidate: Candidate,
    connected: Arc<AtomicBool>,
) -> Attempt {
    let addresses: Vec<SocketAddr> = match &candidate {
        Candidate::Address(address) => vec![*address],
        Candidate::Host(host, port) => match lookup_host((host.as_str(), *port)).await {
            Ok(found) => found.collect(),
            Err(error) => {
                tracing::debug!(%candidate, %error, "couldn't resolve a Fleet member's hostname");
                return Attempt::Unreachable(candidate.to_string());
            }
        },
    };
    let mut result = Attempt::Unreachable(candidate.to_string());
    for address in addresses {
        let Ok(tcp) = TcpStream::connect(address).await else {
            continue;
        };
        connected.store(true, Ordering::Relaxed);
        if let Err(error) = tcp.set_nodelay(true) {
            tracing::debug!(%error, "couldn't turn Nagle's algorithm off on a Fleet connection");
        }
        match ensemblr_fleet::connect(tcp, &secret, &key, channel).await {
            Ok(stream) => return Attempt::Connected(stream, candidate_via(&candidate, address)),
            // A mismatch comes before authentication: the name's next
            // address may still reach the intended Machine. The first one
            // is kept, and outranks a refusal.
            Err(FleetError::Version { ours, theirs }) => {
                if !matches!(result, Attempt::Version { .. }) {
                    result = Attempt::Version { ours, theirs };
                }
            }
            Err(FleetError::Io(error)) => {
                tracing::debug!(%address, %error, "a Fleet handshake broke off");
            }
            Err(error) => {
                tracing::debug!(%address, %error, "a Fleet member closed at the handshake");
                if !matches!(result, Attempt::Version { .. }) {
                    result = Attempt::Refused;
                }
            }
        }
    }
    result
}

fn candidate_via(candidate: &Candidate, address: SocketAddr) -> String {
    match candidate {
        Candidate::Address(_) => address.to_string(),
        Candidate::Host(host, _) => format!("{host} ({address})"),
    }
}
