//! The local webhook: a small HTTP/1.1 server on 127.0.0.1 (ADR 0021).
//!
//! `POST /hooks/<automation id>` with `Authorization: Bearer <secret>`
//! starts a Run of an Automation whose Trigger is the webhook. Only
//! processes on this machine can reach it, and a request carrying `Origin`
//! or a `Host` other than this server's is refused, so a web page in a
//! browser can't call it, even through DNS rebinding. The body is read and
//! thrown away; it never reaches the prompt. Every connection answers once
//! and closes. A client gets [`READ_TIME`] to send its request; waiting for
//! the engine to start the Run has a bound of its own, [`ANSWER_TIME`]. At
//! most [`MAX_CONNECTIONS`] are served at once and [`MAX_PER_PEER`] per
//! address; the rest are refused at once rather than left waiting.

use std::collections::HashMap;
use std::fmt::{self, Write as _};
use std::io;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use concierge_core::{AutomationId, RunId};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{mpsc, oneshot};
use tokio::task::JoinSet;
use tokio::time::timeout;

/// The largest request head read, in bytes.
pub(super) const MAX_HEAD: usize = 16 * 1024;
/// The largest body accepted, in bytes.
pub(super) const MAX_BODY: usize = 64 * 1024;
/// How long a client gets to send its whole request.
const READ_TIME: Duration = Duration::from_secs(10);
/// How long the engine gets to answer a request that was read in full: it
/// may wait its turn to start a Run, and starting one takes time.
const ANSWER_TIME: Duration = Duration::from_secs(60);
/// How long a refused client gets to take its answer and hang up.
const REFUSAL_TIME: Duration = Duration::from_secs(1);
/// How many refusals are being delivered at once; past it the connection is
/// just dropped.
const MAX_REFUSALS: usize = 64;
/// How many connections are served at once.
const MAX_CONNECTIONS: usize = 32;
/// How many of them one peer address may hold.
const MAX_PER_PEER: usize = 8;
/// How many headers a request may carry.
const MAX_HEADERS: usize = 64;

/// A call that got past every check but the secret, for the engine to
/// decide.
pub(super) struct Hit {
    pub(super) automation: AutomationId,
    /// The bearer token, if the request had one.
    pub(super) token: Option<String>,
    pub(super) answer: oneshot::Sender<Answer>,
}

impl fmt::Debug for Hit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Hit")
            .field("automation", &self.automation)
            .field("token", &redacted(self.token.as_ref()))
            .finish_non_exhaustive()
    }
}

/// What a debug print says of a bearer token: that there is one, never what
/// it is.
fn redacted(token: Option<&String>) -> &'static str {
    if token.is_some() {
        "Some(<redacted>)"
    } else {
        "None"
    }
}

/// What the engine made of a [`Hit`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Answer {
    /// A Run started.
    Started(RunId),
    /// The previous Run is still at work, so none started.
    Busy,
    /// The secret was missing or wrong.
    Refused,
    /// There's no such Automation, or its Trigger isn't the webhook.
    Unknown,
    /// The daemon is stopping.
    Stopping,
    /// Starting the Run failed.
    Failed,
}

/// A request that passed the checks [`check`] makes.
#[derive(PartialEq, Eq)]
pub(super) struct Request {
    pub(super) automation: AutomationId,
    pub(super) token: Option<String>,
    /// The body's length, from `Content-Length`.
    pub(super) length: usize,
}

impl fmt::Debug for Request {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Request")
            .field("automation", &self.automation)
            .field("token", &redacted(self.token.as_ref()))
            .field("length", &self.length)
            .finish()
    }
}

/// What the server answers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Response {
    pub(super) status: u16,
    body: String,
}

impl Response {
    fn new(status: u16, body: impl Into<String>) -> Self {
        Self {
            status,
            body: body.into(),
        }
    }

    fn bytes(&self) -> Vec<u8> {
        let mut head = format!(
            "HTTP/1.1 {} {}\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n",
            self.status,
            reason(self.status),
            self.body.len()
        );
        match self.status {
            401 => head.push_str("WWW-Authenticate: Bearer\r\n"),
            405 => head.push_str("Allow: POST\r\n"),
            _ => {}
        }
        head.push_str("\r\n");
        let mut bytes = head.into_bytes();
        bytes.extend_from_slice(self.body.as_bytes());
        bytes
    }
}

impl From<Answer> for Response {
    fn from(answer: Answer) -> Self {
        match answer {
            Answer::Started(run) => Self::new(202, format!("Started Run {run}.\n")),
            Answer::Busy => Self::new(
                429,
                "The previous Run is still at work, so no Run started.\n",
            ),
            Answer::Refused => Self::new(401, "The secret is missing or wrong.\n"),
            Answer::Unknown => not_found(),
            Answer::Stopping => Self::new(503, "Concierge is stopping.\n"),
            Answer::Failed => {
                Self::new(500, "The Run couldn't start; the daemon's log says why.\n")
            }
        }
    }
}

fn not_found() -> Response {
    Response::new(404, "There's no webhook here.\n")
}

const fn reason(status: u16) -> &'static str {
    match status {
        202 => "Accepted",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        408 => "Request Timeout",
        411 => "Length Required",
        413 => "Content Too Large",
        429 => "Too Many Requests",
        431 => "Request Header Fields Too Large",
        503 => "Service Unavailable",
        _ => "Internal Server Error",
    }
}

/// The webhook server's socket, or why there's none.
#[derive(Debug)]
pub(crate) enum WebhookListener {
    /// Listening on 127.0.0.1 and this port.
    Listening(TcpListener, u16),
    /// Turned off in the daemon's configuration.
    Off,
    /// It couldn't listen, for this reason, in words a person can act on.
    Failed(String),
}

impl WebhookListener {
    /// Listens on 127.0.0.1 and `port`; 0 picks a free port. Call it inside
    /// a tokio runtime. A port that is taken doesn't stop the daemon: the
    /// webhook Automations show the problem instead.
    pub(crate) fn bind(port: u16) -> Self {
        let bound = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, port)).and_then(|listener| {
            listener.set_nonblocking(true)?;
            let port = listener.local_addr()?.port();
            Ok((TcpListener::from_std(listener)?, port))
        });
        match bound {
            Ok((listener, port)) => Self::Listening(listener, port),
            Err(error) => {
                tracing::warn!(%error, port, "the webhook server couldn't listen; webhooks won't fire");
                Self::Failed(format!(
                    "The webhook server couldn't listen on 127.0.0.1:{port}: {error}. Set \
                     CONCIERGE_WEBHOOK_PORT to a free port and restart the daemon. Then \
                     rotate the webhook secret of every Automation that has one: whatever \
                     holds port {port} now can read the calls, and the secrets, that were \
                     meant for Concierge."
                ))
            }
        }
    }

    /// The address it listens on, if it does.
    pub(crate) fn address(&self) -> Option<SocketAddr> {
        match self {
            Self::Listening(listener, _) => listener.local_addr().ok(),
            Self::Off | Self::Failed(_) => None,
        }
    }
}

/// How many connections each peer address holds.
type Peers = Arc<Mutex<HashMap<IpAddr, usize>>>;

/// A connection's place among the peer's: given back when dropped, however
/// the connection ends.
struct Place {
    peers: Peers,
    peer: IpAddr,
}

impl Place {
    /// Takes a place for `peer`, or `None` when it holds [`MAX_PER_PEER`].
    fn take(peers: &Peers, peer: IpAddr) -> Option<Self> {
        let mut held = peers.lock().unwrap_or_else(PoisonError::into_inner);
        let count = held.entry(peer).or_insert(0);
        if *count >= MAX_PER_PEER {
            return None;
        }
        *count += 1;
        Some(Self {
            peers: Arc::clone(peers),
            peer,
        })
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let mut held = self.peers.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(count) = held.get_mut(&self.peer) {
            *count = count.saturating_sub(1);
            if *count == 0 {
                held.remove(&self.peer);
            }
        }
    }
}

/// Serves `listener` until the future is dropped, sending every call that
/// passes the checks to `hits`. `port` is the port it listens on, which a
/// request's `Host` must name.
pub(super) async fn serve(listener: TcpListener, port: u16, hits: mpsc::Sender<Hit>) {
    let mut connections = JoinSet::new();
    let mut refusals = JoinSet::new();
    let peers = Peers::default();
    loop {
        tokio::select! {
            accepted = listener.accept() => match accepted {
                Ok((stream, peer)) => {
                    let response = if connections.len() >= MAX_CONNECTIONS {
                        Response::new(503, "Concierge is busy; try again.\n")
                    } else if let Some(place) = Place::take(&peers, peer.ip()) {
                        connections.spawn(answer(stream, port, hits.clone(), place));
                        continue;
                    } else {
                        Response::new(429, "Too many calls at once.\n")
                    };
                    if refusals.len() < MAX_REFUSALS {
                        refusals.spawn(refuse(stream, response));
                    }
                }
                Err(error) => {
                    tracing::warn!(%error, "couldn't accept a webhook call");
                    tokio::time::sleep(Duration::from_millis(100)).await;
                }
            },
            Some(_) = connections.join_next(), if !connections.is_empty() => {}
            Some(_) = refusals.join_next(), if !refusals.is_empty() => {}
        }
    }
}

/// Answers `stream` with `response` without looking at its request, then
/// waits briefly for the client to hang up, so that what it sent doesn't
/// turn the close into a reset that eats the answer. A client that doesn't
/// read or hang up is dropped after [`REFUSAL_TIME`].
async fn refuse(mut stream: TcpStream, response: Response) {
    let delivered = timeout(REFUSAL_TIME, async {
        write(&mut stream, &response).await?;
        let limit = u64::try_from(MAX_HEAD + MAX_BODY).unwrap_or(u64::MAX);
        tokio::io::copy(&mut (&mut stream).take(limit), &mut tokio::io::sink()).await
    })
    .await;
    if !matches!(delivered, Ok(Ok(_))) {
        tracing::debug!("a refused webhook call didn't take its answer");
    }
}

/// Reads one request from `stream`, answers it and closes the connection.
/// `_place` is held until then.
async fn answer(mut stream: TcpStream, port: u16, hits: mpsc::Sender<Hit>, _place: Place) {
    let response = match timeout(READ_TIME, read_request(&mut stream, port)).await {
        Ok(Ok(request)) => match timeout(ANSWER_TIME, dispatch(request, &hits)).await {
            Ok(response) => response,
            Err(_) => Response::new(503, "Concierge didn't start the Run in time.\n"),
        },
        Ok(Err(Some(response))) => response,
        // The client went away before sending a whole request.
        Ok(Err(None)) => return,
        Err(_) => Response::new(408, "The request took too long.\n"),
    };
    if let Err(error) = write(&mut stream, &response).await {
        tracing::debug!(%error, "couldn't answer a webhook call");
    }
}

async fn write(stream: &mut TcpStream, response: &Response) -> io::Result<()> {
    stream.write_all(&response.bytes()).await?;
    stream.shutdown().await
}

/// Reads the whole request on `stream`, body included. When it can't be
/// served, the answer to give, or `None` if the client ended early.
async fn read_request(stream: &mut TcpStream, port: u16) -> Result<Request, Option<Response>> {
    let (head, already) = match read_head(stream).await {
        Ok(Some(read)) => read,
        Ok(None) => return Err(Some(Response::new(431, "The request head is too large.\n"))),
        Err(error) => {
            tracing::debug!(%error, "a webhook call ended early");
            return Err(None);
        }
    };
    let request = check(&head, port).map_err(Some)?;
    if let Err(error) = discard(stream, request.length.saturating_sub(already)).await {
        tracing::debug!(%error, "a webhook call ended before its body");
        return Err(None);
    }
    Ok(request)
}

/// Hands `request` to the engine and answers what it makes of it.
async fn dispatch(request: Request, hits: &mpsc::Sender<Hit>) -> Response {
    let (answer, answered) = oneshot::channel();
    let hit = Hit {
        automation: request.automation,
        token: request.token,
        answer,
    };
    if hits.send(hit).await.is_err() {
        return Answer::Stopping.into();
    }
    answered.await.unwrap_or(Answer::Stopping).into()
}

/// Reads up to the end of the request head. Answers the head and how many
/// bytes of body came with it, or `None` when the head is larger than
/// [`MAX_HEAD`].
async fn read_head(stream: &mut TcpStream) -> io::Result<Option<(Vec<u8>, usize)>> {
    let mut buffer = Vec::with_capacity(1024);
    loop {
        let searched_from = buffer.len().saturating_sub(3);
        if stream.read_buf(&mut buffer).await? == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        let end = buffer.get(searched_from..).and_then(|unsearched| {
            unsearched
                .windows(4)
                .position(|window| window == b"\r\n\r\n")
        });
        if let Some(end) = end {
            let body_start = searched_from + end + 4;
            if body_start > MAX_HEAD {
                return Ok(None);
            }
            let body = buffer.split_off(body_start);
            return Ok(Some((buffer, body.len())));
        }
        if buffer.len() > MAX_HEAD {
            return Ok(None);
        }
    }
}

/// Reads and drops `length` bytes of body.
async fn discard(stream: &mut TcpStream, length: usize) -> io::Result<()> {
    let wanted = u64::try_from(length).unwrap_or(u64::MAX);
    let read = tokio::io::copy(&mut (&mut *stream).take(wanted), &mut tokio::io::sink()).await?;
    if read < wanted {
        return Err(io::ErrorKind::UnexpectedEof.into());
    }
    Ok(())
}

/// Checks a whole request head against everything but the secret.
pub(super) fn check(head: &[u8], port: u16) -> Result<Request, Response> {
    let mut headers = [httparse::EMPTY_HEADER; MAX_HEADERS];
    let mut parsed = httparse::Request::new(&mut headers);
    match parsed.parse(head) {
        Ok(httparse::Status::Complete(_)) => {}
        Ok(httparse::Status::Partial) | Err(_) => {
            return Err(Response::new(400, "That isn't an HTTP request.\n"));
        }
    }
    let header = |name: &str| {
        parsed
            .headers
            .iter()
            .find(|header| header.name.eq_ignore_ascii_case(name))
            .map(|header| String::from_utf8_lossy(header.value).trim().to_owned())
    };
    if header("origin").is_some() {
        return Err(Response::new(
            403,
            "Requests from web pages can't call a webhook.\n",
        ));
    }
    if !header("host").is_some_and(|host| is_own_host(&host, port)) {
        return Err(Response::new(
            403,
            format!("The Host must be 127.0.0.1:{port} or localhost:{port}.\n"),
        ));
    }
    let automation = parsed
        .path
        .and_then(|path| path.split('?').next())
        .and_then(|path| path.strip_prefix("/hooks/"))
        .and_then(|id| id.parse::<AutomationId>().ok())
        .ok_or_else(not_found)?;
    if parsed.method != Some("POST") {
        return Err(Response::new(405, "A webhook takes POST.\n"));
    }
    if header("transfer-encoding").is_some() {
        return Err(Response::new(411, "Send the body with a Content-Length.\n"));
    }
    let length = match header("content-length") {
        None => 0,
        Some(length) => length
            .parse::<usize>()
            .map_err(|_| Response::new(400, "The Content-Length isn't a number.\n"))?,
    };
    if length > MAX_BODY {
        let mut message = String::new();
        // Writing to a String can't fail.
        let _infallible = writeln!(message, "The body may be {MAX_BODY} bytes at most.");
        return Err(Response::new(413, message));
    }
    let token = header("authorization").and_then(|value| {
        let (scheme, token) = value.split_once(' ')?;
        scheme
            .eq_ignore_ascii_case("bearer")
            .then(|| token.trim().to_owned())
    });
    Ok(Request {
        automation,
        token,
        length,
    })
}

/// Whether `host` names this server: 127.0.0.1 or localhost, on `port`.
fn is_own_host(host: &str, port: u16) -> bool {
    let Some((name, named_port)) = host.rsplit_once(':') else {
        return false;
    };
    named_port.parse::<u16>() == Ok(port)
        && (name == "127.0.0.1" || name.eq_ignore_ascii_case("localhost"))
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::*;

    const PORT: u16 = 47831;

    fn id() -> AutomationId {
        AutomationId::from_uuid(Uuid::now_v7())
    }

    fn head(lines: &[&str]) -> Vec<u8> {
        let mut head = lines.join("\r\n");
        head.push_str("\r\n\r\n");
        head.into_bytes()
    }

    fn status(head: &[u8]) -> u16 {
        check(head, PORT).map_or_else(|response| response.status, |_| 200)
    }

    #[test]
    fn a_post_with_a_bearer_secret_passes_with_its_token() {
        let automation = id();
        let request = check(
            &head(&[
                &format!("POST /hooks/{automation} HTTP/1.1"),
                "Host: 127.0.0.1:47831",
                "Authorization: Bearer s3cret",
                "Content-Length: 5",
            ]),
            PORT,
        )
        .unwrap();

        assert_eq!(
            request,
            Request {
                automation,
                token: Some("s3cret".to_owned()),
                length: 5,
            }
        );
    }

    #[test]
    fn localhost_is_a_host_too_and_a_missing_secret_is_left_to_the_engine() {
        let request = check(
            &head(&[
                &format!("POST /hooks/{} HTTP/1.1", id()),
                "Host: LocalHost:47831",
            ]),
            PORT,
        )
        .unwrap();

        assert_eq!(request.token, None);
    }

    #[test]
    fn a_request_from_a_web_page_is_forbidden() {
        let path = format!("POST /hooks/{} HTTP/1.1", id());

        assert_eq!(
            status(&head(&[
                &path,
                "Host: 127.0.0.1:47831",
                "Origin: https://example.com"
            ])),
            403
        );
        assert_eq!(status(&head(&[&path, "Host: evil.example:47831"])), 403);
        assert_eq!(status(&head(&[&path, "Host: 127.0.0.1:80"])), 403);
        assert_eq!(status(&head(&[&path])), 403);
    }

    #[test]
    fn anything_but_a_hook_path_is_not_found_and_anything_but_post_not_allowed() {
        let host = "Host: 127.0.0.1:47831";

        assert_eq!(status(&head(&["POST /hooks/nope HTTP/1.1", host])), 404);
        assert_eq!(status(&head(&["POST / HTTP/1.1", host])), 404);
        assert_eq!(
            status(&head(&[&format!("GET /hooks/{} HTTP/1.1", id()), host])),
            405
        );
    }

    #[test]
    fn a_body_too_large_or_without_a_length_is_refused() {
        let path = format!("POST /hooks/{} HTTP/1.1", id());
        let host = "Host: 127.0.0.1:47831";
        let large = format!("Content-Length: {}", MAX_BODY + 1);

        assert_eq!(status(&head(&[&path, host, &large])), 413);
        assert_eq!(
            status(&head(&[&path, host, "Transfer-Encoding: chunked"])),
            411
        );
        assert_eq!(status(&head(&[&path, host, "Content-Length: lots"])), 400);
        assert_eq!(status(b"\x00\x01garbage\r\n\r\n"), 400);
    }

    #[test]
    fn every_answer_closes_the_connection_and_says_how_long_it_is() {
        let response: Response = Answer::Refused.into();
        let text = String::from_utf8(response.bytes()).unwrap();

        assert!(text.starts_with("HTTP/1.1 401 Unauthorized\r\n"), "{text}");
        assert!(text.contains("Connection: close\r\n"), "{text}");
        assert!(text.contains("WWW-Authenticate: Bearer\r\n"), "{text}");
        assert!(
            text.contains(&format!("Content-Length: {}\r\n", response.body.len())),
            "{text}"
        );
    }

    #[test]
    fn a_peer_holds_at_most_its_share_of_connections_and_gives_them_back() {
        let peers = Peers::default();
        let peer = IpAddr::V4(Ipv4Addr::LOCALHOST);
        let other = IpAddr::V4(Ipv4Addr::new(127, 0, 0, 2));

        let held: Vec<Place> = (0..MAX_PER_PEER)
            .map(|_| Place::take(&peers, peer).unwrap())
            .collect();

        assert!(Place::take(&peers, peer).is_none());
        assert!(Place::take(&peers, other).is_some());
        drop(held);
        assert!(Place::take(&peers, peer).is_some());
        assert!(peers.lock().unwrap().len() <= 1);
    }

    #[test]
    fn a_bearer_token_never_shows_in_a_debug_print() {
        let automation = id();
        let request = check(
            &head(&[
                &format!("POST /hooks/{automation} HTTP/1.1"),
                "Host: 127.0.0.1:47831",
                "Authorization: Bearer s3cret",
            ]),
            PORT,
        )
        .unwrap();
        let (answer, _answered) = oneshot::channel();
        let hit = Hit {
            automation,
            token: request.token.clone(),
            answer,
        };

        let printed = format!("{request:?} {hit:?}");

        assert!(!printed.contains("s3cret"), "{printed}");
        assert!(printed.contains("<redacted>"), "{printed}");
    }

    #[test]
    fn a_port_that_is_taken_says_to_rotate_the_secrets() {
        let taken = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = taken.local_addr().unwrap().port();

        let WebhookListener::Failed(problem) = WebhookListener::bind(port) else {
            panic!("the port is taken");
        };

        assert!(problem.contains("CONCIERGE_WEBHOOK_PORT"), "{problem}");
        assert!(problem.contains("rotate the webhook secret"), "{problem}");
    }
}
