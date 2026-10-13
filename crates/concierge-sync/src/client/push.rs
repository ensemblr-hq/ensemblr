//! The WebSocket the Sync server pushes [`Push`] messages down.

use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use tokio::net::TcpStream;
use tokio::time::{Instant, sleep, timeout};
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::HeaderValue;
use tokio_tungstenite::tungstenite::http::header::AUTHORIZATION;
use tokio_tungstenite::tungstenite::{self, Message};
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream};

use super::{REQUEST_TIMEOUT, SyncError, bearer, install_crypto};
use crate::wire::{PUSH_PATH, Push};

/// How often the daemon pings the server when nothing else is said.
const PING_EVERY: Duration = Duration::from_secs(30);

/// How long the server can stay silent, pings unanswered, before the
/// socket counts as gone: a laptop that slept or a network that changed
/// leaves a socket that never closes by itself.
const SILENCE_LIMIT: Duration = Duration::from_secs(75);

/// One Machine's push socket, open and signed in.
#[derive(Debug)]
pub struct PushSocket {
    stream: WebSocketStream<MaybeTlsStream<TcpStream>>,
    last_heard: Instant,
}

impl PushSocket {
    /// Opens the socket at `url` with `token`. A `401` whose body can't
    /// be read is [`Opened::Unauthorized`]: the handshake may not carry the
    /// server's [`ErrorBody`](crate::wire::ErrorBody), so the caller asks
    /// another way whether the token is signed out.
    pub(super) async fn connect(url: String, token: &str) -> Result<Self, Opened> {
        install_crypto();
        let mut request = url
            .into_client_request()
            .map_err(|error| Opened::Failed(unreachable(&error)))?;
        let authorization = HeaderValue::from_str(&bearer(token))
            .map_err(|_| Opened::Failed(SyncError::Refused(signed_out())))?;
        request.headers_mut().insert(AUTHORIZATION, authorization);
        let connected = timeout(REQUEST_TIMEOUT, tokio_tungstenite::connect_async(request))
            .await
            .map_err(|_| {
                Opened::Failed(SyncError::Unreachable {
                    reason: super::TIMED_OUT.to_owned(),
                })
            })?;
        match connected {
            Ok((stream, _response)) => Ok(Self {
                stream,
                last_heard: Instant::now(),
            }),
            Err(tungstenite::Error::Http(response)) => {
                let status = response.status().as_u16();
                let server = response
                    .headers()
                    .get("Server")
                    .and_then(|value| value.to_str().ok());
                let body = response.body().as_deref().unwrap_or_default();
                let readable = serde_json::from_slice::<crate::wire::ErrorBody>(body).is_ok();
                if status == 401 && !readable {
                    Err(Opened::Unauthorized)
                } else {
                    Err(Opened::Failed(SyncError::from_answer(status, server, body)))
                }
            }
            Err(error) => Err(Opened::Failed(unreachable(&error))),
        }
    }

    /// The next message the server pushes, or `None` once it closes the
    /// socket. A socket that breaks, or a server silent for longer than
    /// [`SILENCE_LIMIT`], is a [`SyncError::Unreachable`]; open it again.
    pub async fn next(&mut self) -> Option<Result<Push, SyncError>> {
        loop {
            let silence = self.last_heard + SILENCE_LIMIT;
            if Instant::now() >= silence {
                return Some(Err(SyncError::Unreachable {
                    reason: format!(
                        "{PUSH_PATH} said nothing for {} seconds",
                        SILENCE_LIMIT.as_secs()
                    ),
                }));
            }
            let frame = tokio::select! {
                frame = self.stream.next() => frame,
                () = sleep(PING_EVERY.min(silence - Instant::now())) => {
                    if let Err(error) = self.stream.send(Message::Ping(tungstenite::Bytes::new())).await {
                        return Some(Err(unreachable(&error)));
                    }
                    continue;
                }
            };
            self.last_heard = Instant::now();
            match frame {
                None | Some(Ok(Message::Close(_))) => return None,
                Some(Err(error)) => return Some(Err(unreachable(&error))),
                Some(Ok(Message::Text(text))) => {
                    // A message this crate can't read at all is skipped, as
                    // a kind it doesn't know is.
                    if let Ok(push) = serde_json::from_str::<Push>(text.as_str()) {
                        return Some(Ok(push));
                    }
                }
                Some(Ok(_)) => {}
            }
        }
    }
}

/// Why the push socket didn't open.
pub(super) enum Opened {
    /// The handshake answered `401` with nothing readable.
    Unauthorized,
    /// Any other failure.
    Failed(SyncError),
}

/// The refusal a token that can't go in a header stands for: no server
/// would take it.
fn signed_out() -> crate::wire::ErrorBody {
    crate::wire::ErrorBody {
        kind: crate::wire::ErrorKind::SignedOut,
        message: "This Machine isn't signed in.".to_owned(),
        retry_after_seconds: None,
    }
}

fn unreachable(error: &tungstenite::Error) -> SyncError {
    SyncError::Unreachable {
        reason: error.to_string(),
    }
}
