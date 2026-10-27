//! Concierge's half of the Bridge's wire (ADR 0124): `GET /health` and
//! `POST /invoke` on Ensemblr's loopback control server. Short calls use
//! `ureq` outside the async runtime. The message poll uses a small async
//! HTTP client, so dropping it closes the socket and Ensemblr stops counting
//! that Concierge as connected. Every wait and read is bounded.

use std::net::Ipv4Addr;
use std::time::Duration;

use ensemblr_bridge::{AnswerError, TakeConciergeMessages, Taken, answer, invoke_body, ops::TAKE};
use serde::Serialize;
use serde::de::DeserializeOwned;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::time::timeout;

use super::Endpoint;

/// How long `/health` gets to answer.
pub(super) const HEALTH_TIMEOUT: Duration = Duration::from_secs(2);

/// How long a Bridge op other than message polling gets.
pub(super) const CALL_TIMEOUT: Duration = Duration::from_secs(10);

/// The largest answer body read: far more than the Bridge ops' results ever
/// take, while bounding an untrusted loopback process's memory use.
const MAX_ANSWER: usize = 1 << 20;

/// The largest response head read from the loopback server.
const MAX_HEAD: usize = 16 << 10;

/// The most response headers Ensemblr's small answers may carry.
const MAX_HEADERS: usize = 32;

/// Why a call gave no result.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub(crate) enum CallError {
    /// Nothing answered in time, or the connection broke.
    #[error("Ensemblr didn't answer")]
    Unreachable,
    /// The server doesn't know the token: 401.
    #[error("Ensemblr refused Concierge's token")]
    Unauthorized,
    /// The answer isn't HTTP, or its status isn't one the wire has.
    #[error("Ensemblr's answer isn't one Concierge reads")]
    Malformed,
    /// The envelope refused the call, or its result isn't the one asked for.
    #[error(transparent)]
    Answer(#[from] AnswerError),
}

impl CallError {
    /// Whether Ensemblr explicitly says the Task token is not permitted,
    /// rather than the call merely failing transiently.
    pub(crate) fn denies_permission(&self) -> bool {
        matches!(
            self,
            Self::Answer(AnswerError::Refused { code, .. }) if code == "denied-permission"
        )
    }
}

/// Whether the server at `endpoint` knows its token: `GET /health`.
pub(super) async fn health(endpoint: &Endpoint) -> Result<(), CallError> {
    let endpoint = endpoint.clone();
    let (status, _) =
        tokio::task::spawn_blocking(move || request(&endpoint, "/health", None, HEALTH_TIMEOUT))
            .await
            .map_err(|_| CallError::Unreachable)??;
    match status {
        200 => Ok(()),
        401 => Err(CallError::Unauthorized),
        _ => Err(CallError::Malformed),
    }
}

/// The result of `op` with `args`, waiting at most `limit`: `POST /invoke`,
/// whose answer is always a 200 holding the envelope.
pub(super) async fn invoke<T: DeserializeOwned>(
    endpoint: &Endpoint,
    op: &str,
    args: &impl Serialize,
    limit: Duration,
) -> Result<T, CallError> {
    let body = invoke_body(op, args).to_string().into_bytes();
    let endpoint = endpoint.clone();
    let (status, body) =
        tokio::task::spawn_blocking(move || request(&endpoint, "/invoke", Some(&body), limit))
            .await
            .map_err(|_| CallError::Unreachable)??;
    match status {
        200 => Ok(answer(&body)?),
        401 => Err(CallError::Unauthorized),
        _ => Err(CallError::Malformed),
    }
}

/// Calls `path` with the endpoint's token and optional JSON `body`, through
/// no proxy, and reads a bounded answer within `limit`.
fn request(
    endpoint: &Endpoint,
    path: &str,
    body: Option<&[u8]>,
    limit: Duration,
) -> Result<(u16, Vec<u8>), CallError> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .proxy(None)
        .timeout_global(Some(limit))
        .build()
        .into();
    let url = format!("http://127.0.0.1:{}{path}", endpoint.port);
    let authorization = format!("Bearer {}", endpoint.token);
    let response = match body {
        Some(body) => agent
            .post(url)
            .header("Authorization", authorization.as_str())
            .header("Accept", "application/json")
            .header("Content-Type", "application/json")
            .send(body),
        None => agent
            .get(url)
            .header("Authorization", authorization.as_str())
            .header("Accept", "application/json")
            .call(),
    };
    let mut response = response.map_err(|_| CallError::Unreachable)?;
    let status = response.status().as_u16();
    let body = response
        .body_mut()
        .with_config()
        .limit(u64::try_from(MAX_ANSWER + 1).unwrap_or(u64::MAX))
        .read_to_vec()
        .map_err(|_| CallError::Malformed)?;
    if body.len() <= MAX_ANSWER {
        Ok((status, body))
    } else {
        Err(CallError::Malformed)
    }
}

/// One cancellable `takeConciergeMessages` long poll. Dropping this future
/// drops its stream, which is the hang-up signal to Ensemblr's server.
pub(super) async fn take(
    endpoint: &Endpoint,
    args: &TakeConciergeMessages,
    limit: Duration,
) -> Result<Taken, CallError> {
    timeout(limit, take_exchange(endpoint, args))
        .await
        .map_err(|_| CallError::Unreachable)?
}

/// One HTTP exchange for [`take`].
async fn take_exchange(
    endpoint: &Endpoint,
    args: &TakeConciergeMessages,
) -> Result<Taken, CallError> {
    let body = invoke_body(TAKE, args).to_string().into_bytes();
    let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, endpoint.port))
        .await
        .map_err(|_| CallError::Unreachable)?;
    let head = format!(
        "POST /invoke HTTP/1.1\r\nHost: 127.0.0.1:{}\r\n\
         Authorization: Bearer {}\r\nAccept: application/json\r\nConnection: close\r\n",
        endpoint.port, endpoint.token
    );
    let mut request = format!(
        "{head}Content-Type: application/json\r\nContent-Length: {}\r\n\r\n",
        body.len()
    )
    .into_bytes();
    request.extend_from_slice(&body);
    stream
        .write_all(&request)
        .await
        .map_err(|_| CallError::Unreachable)?;

    let cap = u64::try_from(MAX_HEAD + MAX_ANSWER + 1).unwrap_or(u64::MAX);
    let mut response = Vec::new();
    (&mut stream)
        .take(cap)
        .read_to_end(&mut response)
        .await
        .map_err(|_| CallError::Unreachable)?;
    let (status, body) = parse_response(&response)?;
    match status {
        200 => Ok(answer(&body)?),
        401 => Err(CallError::Unauthorized),
        _ => Err(CallError::Malformed),
    }
}

/// Reads the status and bounded body of one complete HTTP/1.1 response.
fn parse_response(response: &[u8]) -> Result<(u16, Vec<u8>), CallError> {
    let mut headers = [httparse::EMPTY_HEADER; MAX_HEADERS];
    let mut parsed = httparse::Response::new(&mut headers);
    let head = match parsed.parse(response) {
        Ok(httparse::Status::Complete(head)) if head <= MAX_HEAD => head,
        Ok(httparse::Status::Complete(_) | httparse::Status::Partial) | Err(_) => {
            return Err(CallError::Malformed);
        }
    };
    let status = parsed.code.ok_or(CallError::Malformed)?;
    let body = response.get(head..).ok_or(CallError::Malformed)?;
    if body.len() > MAX_ANSWER {
        return Err(CallError::Malformed);
    }
    Ok((status, body.to_vec()))
}
