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
//! that completes wins, as RFC 8305 does for connections. Each address a
//! hostname resolves to is a candidate of its own, and one that is this
//! Machine's own listener is never one (ADR 0279).

use std::collections::VecDeque;
use std::fmt;
use std::net::SocketAddr;
use std::pin::pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use ensemblr_core::fleet::{FleetMember, MachineKey};
use ensemblr_core::product::Channel;
use ensemblr_fleet::{FleetError, FleetStream, MachineSecret};
use ensemblr_protocol::{
    TUNNEL_LINE_MAX, TunnelAnswer, TunnelFailure, TunnelRequest, parse_tunnel_line, tunnel_line,
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpStream, UnixStream, lookup_host};
use tokio::task::JoinSet;
use tokio::time::{Instant, sleep, timeout};

use super::{listen, runner};
use crate::shared::{Shared, StartError};
use ensemblr_socket::local::{Listening, SocketLock};

/// How far apart candidates start.
const STAGGER: Duration = Duration::from_millis(250);

/// How long a member gets to answer the app's tunnel, all candidates together.
const DIAL_DEADLINE: Duration = Duration::from_secs(10);

/// How long the app gets to send its one line.
const LINE_WAIT: Duration = Duration::from_secs(10);

/// Binds `shared`'s Fleet tunnel under its own sibling claim.
/// # Errors
/// Returns an instance claim or private listener setup error.
pub(super) fn bind(shared: &Shared) -> Result<Listening, StartError> {
    Ok(SocketLock::take(&shared.config.places.fleet_tunnel_socket())?.bind()?)
}

/// Accepts the app's requests until aborted; each tunnel runs in this task's
/// own set, so ending the listener ends the tunnels. A process an agent
/// started is closed without an answer (ADR 0237): the tunnel copies bytes
/// it doesn't read, so the member's daemon couldn't tell it from the app.
pub(super) async fn run(shared: Arc<Shared>, listener: Listening) {
    let mut tunnels = JoinSet::new();
    loop {
        tokio::select! {
            accepted = listener.accept() => match accepted {
                Ok((stream, pid)) => {
                    tunnels.spawn(admit(Arc::clone(&shared), stream, pid));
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
/// * `pid` - The process identity from the accepted socket credentials.
async fn admit(shared: Arc<Shared>, stream: UnixStream, pid: Option<i32>) {
    if let Some(agent) = crate::agent_mark::agent_of(&shared, pid).await {
        tracing::warn!(%agent, "turned away a process an agent started from the Fleet's tunnel socket");
        return;
    }
    serve(shared, stream).await;
}

/// One tunnel: the request, the dial, the answer, then the bytes. How the dial
/// of a member at its own endpoints ended is noted: a refusal before the answer,
/// a passed handshake beside the answer and the bytes. The app sends its `Hello`
/// only once answered, and the member hangs up when none comes within a second,
/// so the answer never waits for the change lock (ADR 0279).
///
/// # Arguments
///
/// * `shared` - The daemon.
/// * `stream` - The client's connection to `fleet.sock`.
pub(super) async fn serve(shared: Arc<Shared>, mut stream: UnixStream) {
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
    let known = runner::Known::now(&shared);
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
    let member = member_dialed(&shared, &request);
    let own = listen::own(&shared);
    let channel = shared.config.product.channel;
    let opened = dial(&secret, channel, &request, own, DIAL_DEADLINE).await;
    let admitted = runner::admission(&opened);
    let noting = async {
        if let Some(member) = &member {
            runner::note_dial(&shared, &known, member, admitted).await;
        }
    };
    match opened {
        Ok((remote, via)) => {
            let carrying = async move {
                if answer(&mut stream, &TunnelAnswer::Open { via }).await {
                    relay(stream, remote).await;
                }
            };
            tokio::join!(noting, carrying);
        }
        Err(failure) => {
            noting.await;
            tracing::debug!(%failure, "a tunnel didn't open");
            answer(&mut stream, &TunnelAnswer::Failed { failure }).await;
        }
    }
}

/// The member `request` dials, when it is one now and `request` names only its
/// own endpoints: a client chose them, and only those say anything of the
/// member.
fn member_dialed(shared: &Shared, request: &TunnelRequest) -> Option<FleetMember> {
    let member = shared.fleet.list().members.remove(&request.key)?;
    let own = request_for(&member);
    let at_its_own = request
        .addresses
        .iter()
        .all(|address| own.addresses.contains(address))
        && request
            .hostnames
            .iter()
            .all(|host| own.hostnames.contains(host));
    at_its_own.then_some(member)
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
    /// With the hostname that resolved to it, if one did.
    Address(SocketAddr, Option<String>),
    Host(String, u16),
}

impl fmt::Display for Candidate {
    /// Writes where it is, as a failure and a tunnel's answer name it.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Address(address, None) => write!(f, "{address}"),
            Self::Address(address, Some(host)) => write!(f, "{host} ({address})"),
            Self::Host(host, port) => write!(f, "{host}:{port}"),
        }
    }
}

/// How one candidate went. What it learned of the member is in [`Seen`].
enum Attempt {
    Connected(FleetStream<TcpStream>, String),
    /// A hostname's addresses, each still to try.
    Resolved(Vec<Candidate>),
    Failed,
}

/// What the attempts of one dial learned so far. Each writes as it learns, so
/// that one that is still waiting when the dial ends takes nothing with it.
#[derive(Default)]
struct Seen {
    /// Some address took a TCP connection.
    connected: AtomicBool,
    /// Some address answered and closed on this Machine, or for another one.
    refused: AtomicBool,
    /// The first version mismatch: it comes before authentication, so another
    /// address may still reach the intended Machine.
    mismatch: OnceLock<(u16, u16)>,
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
///
/// # Arguments
///
/// * `secret` - This Machine's key.
/// * `channel` - The build's release channel.
/// * `request` - Whom, and at which addresses and hostnames.
/// * `own` - Whether an address is this Machine's own listener, which is never
///   dialed.
/// * `patience` - How long all candidates get together.
///
/// # Errors
///
/// Whether it ran out of candidates or of `patience`, the first of these that
/// an address showed: a version mismatch, a refusal, then nothing that
/// answered in time or at all.
pub(super) async fn dial(
    secret: &Arc<MachineSecret>,
    channel: Channel,
    request: &TunnelRequest,
    own: impl Fn(SocketAddr) -> bool + Send,
    patience: Duration,
) -> Result<(FleetStream<TcpStream>, String), TunnelFailure> {
    let candidates: Vec<Candidate> = request
        .addresses
        .iter()
        .filter(|address| !own(**address))
        .map(|address| Candidate::Address(*address, None))
        .chain(
            request
                .hostnames
                .iter()
                .map(|(host, port)| Candidate::Host(host.clone(), *port)),
        )
        .collect();
    let tried = || candidates.iter().map(ToString::to_string).collect();
    let seen = Arc::new(Seen::default());
    let mut waiting: VecDeque<Candidate> = candidates.iter().cloned().collect();
    let mut attempts = JoinSet::new();
    let launch = |attempts: &mut JoinSet<Attempt>, waiting: &mut VecDeque<Candidate>| {
        if let Some(candidate) = waiting.pop_front() {
            attempts.spawn(attempt(
                Arc::clone(secret),
                request.key,
                channel,
                candidate,
                Arc::clone(&seen),
            ));
        }
    };
    let deadline = Instant::now() + patience;
    let mut stagger = pin!(sleep(STAGGER));
    launch(&mut attempts, &mut waiting);
    let mut late = false;
    while !(late || attempts.is_empty() && waiting.is_empty()) {
        tokio::select! {
            Some(done) = attempts.join_next(), if !attempts.is_empty() => {
                match done {
                    Ok(Attempt::Connected(stream, via)) => return Ok((stream, via)),
                    Ok(Attempt::Resolved(found)) => waiting.extend(found.into_iter().filter(
                        |candidate| !matches!(candidate, Candidate::Address(address, _) if own(*address)),
                    )),
                    Ok(Attempt::Failed) => {}
                    Err(error) => tracing::debug!(%error, "a dial attempt failed to finish"),
                }
                launch(&mut attempts, &mut waiting);
                stagger.as_mut().reset(Instant::now() + STAGGER);
            }
            () = &mut stagger, if !waiting.is_empty() => {
                launch(&mut attempts, &mut waiting);
                stagger.as_mut().reset(Instant::now() + STAGGER);
            }
            () = tokio::time::sleep_until(deadline) => late = true,
        }
    }
    if let Some(&(ours, theirs)) = seen.mismatch.get() {
        return Err(TunnelFailure::FleetVersion { ours, theirs });
    }
    Err(if seen.refused.load(Ordering::Relaxed) {
        TunnelFailure::NotAdmitted
    } else if late && seen.connected.load(Ordering::Relaxed) {
        TunnelFailure::Timeout
    } else {
        TunnelFailure::Unreachable { tried: tried() }
    })
}

/// One candidate: resolve it if it is a name, else connect and handshake.
///
/// # Arguments
///
/// * `secret` - This Machine's key.
/// * `key` - The member expected to answer.
/// * `channel` - The build's release channel.
/// * `candidate` - Where to try.
/// * `seen` - Takes what this address shows of the member.
///
/// # Returns
///
/// The connection, a hostname's addresses, or that it gave nothing.
async fn attempt(
    secret: Arc<MachineSecret>,
    key: MachineKey,
    channel: Channel,
    candidate: Candidate,
    seen: Arc<Seen>,
) -> Attempt {
    let address = match &candidate {
        Candidate::Address(address, _) => *address,
        Candidate::Host(host, port) => {
            return match lookup_host((host.as_str(), *port)).await {
                Ok(found) => Attempt::Resolved(
                    found
                        .map(|address| Candidate::Address(address, Some(host.clone())))
                        .collect(),
                ),
                Err(error) => {
                    tracing::debug!(%candidate, %error, "couldn't resolve a Fleet member's hostname");
                    Attempt::Failed
                }
            };
        }
    };
    let Ok(tcp) = TcpStream::connect(address).await else {
        return Attempt::Failed;
    };
    seen.connected.store(true, Ordering::Relaxed);
    if let Err(error) = tcp.set_nodelay(true) {
        tracing::debug!(%error, "couldn't turn Nagle's algorithm off on a Fleet connection");
    }
    match ensemblr_fleet::connect(tcp, &secret, &key, channel).await {
        Ok(stream) => return Attempt::Connected(stream, candidate.to_string()),
        Err(FleetError::Version { ours, theirs }) => {
            let _first = seen.mismatch.set((ours, theirs));
        }
        Err(FleetError::Io(error)) => {
            tracing::debug!(%address, %error, "a Fleet handshake broke off");
        }
        Err(error) => {
            tracing::debug!(%address, %error, "a Fleet member closed at the handshake");
            seen.refused.store(true, Ordering::Relaxed);
        }
    }
    Attempt::Failed
}
