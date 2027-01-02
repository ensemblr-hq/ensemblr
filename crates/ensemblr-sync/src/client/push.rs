//! The WebSocket the Sync server pushes [`Push`] messages down.

use std::mem;
use std::time::Duration;

use ensemblr_host::awake::SLEEP;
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

/// How long the server has to send something once this Machine woke from a
/// sleep (ADR 0334).
const WOKEN_LIMIT: Duration = Duration::from_secs(5);

/// How often the socket looks at its clocks, and so how late it notices a
/// wake.
const TICK: Duration = Duration::from_secs(1);

/// One Machine's push socket, open and signed in.
#[derive(Debug)]
pub struct PushSocket {
    stream: WebSocketStream<MaybeTlsStream<TcpStream>>,
    /// Since when the server has said nothing.
    last_heard: Instant,
    /// How long it can stay silent from `last_heard`.
    limit: Duration,
    /// When the next ping goes.
    ping_at: Instant,
    /// The clock a wake is read from.
    clock: fn() -> Duration,
    /// What `clock` last said.
    slept: Duration,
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
                limit: SILENCE_LIMIT,
                ping_at: Instant::now() + PING_EVERY,
                clock: ensemblr_host::awake::slept,
                slept: ensemblr_host::awake::slept(),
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
    /// [`SILENCE_LIMIT`], or than [`WOKEN_LIMIT`] after this Machine woke, is a
    /// [`SyncError::Unreachable`]; open it again.
    ///
    /// # Remarks
    ///
    /// The clocks are looked at only once the socket has nothing more, so what
    /// arrived before a sleep and is read after the wake doesn't stand for an
    /// answer. A message this crate can't read at all is skipped, as a kind it
    /// doesn't know is.
    pub async fn next(&mut self) -> Option<Result<Push, SyncError>> {
        loop {
            let silence = self.last_heard + self.limit;
            let now = Instant::now();
            if now >= silence {
                return Some(Err(SyncError::Unreachable {
                    reason: format!(
                        "{PUSH_PATH} said nothing for {} seconds",
                        self.limit.as_secs()
                    ),
                }));
            }
            let frame = tokio::select! {
                biased;
                frame = self.stream.next() => frame,
                () = sleep(TICK.min(silence - now)) => {
                    if let Err(error) = self.look().await {
                        return Some(Err(unreachable(&error)));
                    }
                    continue;
                }
            };
            self.last_heard = Instant::now();
            self.limit = SILENCE_LIMIT;
            self.ping_at = self.last_heard + PING_EVERY;
            match frame {
                None | Some(Ok(Message::Close(_))) => return None,
                Some(Err(error)) => return Some(Err(unreachable(&error))),
                Some(Ok(Message::Text(text))) => {
                    if let Ok(push) = serde_json::from_str::<Push>(text.as_str()) {
                        return Some(Ok(push));
                    }
                }
                Some(Ok(_)) => {}
            }
        }
    }

    /// Looks at the clocks, and pings the server when one is due: every
    /// [`PING_EVERY`] of silence, and at once after a wake, from which the
    /// server then has [`WOKEN_LIMIT`].
    ///
    /// # Errors
    ///
    /// When the ping can't be sent.
    async fn look(&mut self) -> Result<(), tungstenite::Error> {
        let slept = (self.clock)();
        let woke = slept.saturating_sub(mem::replace(&mut self.slept, slept)) >= SLEEP;
        let now = Instant::now();
        if woke {
            self.last_heard = now;
            self.limit = WOKEN_LIMIT;
        }
        if woke || now >= self.ping_at {
            self.ping_at = now + PING_EVERY;
            self.stream
                .send(Message::Ping(tungstenite::Bytes::new()))
                .await?;
        }
        Ok(())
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

/// A socket that failed with `error`, as the caller hears of it.
fn unreachable(error: &tungstenite::Error) -> SyncError {
    SyncError::Unreachable {
        reason: error.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::time::Duration;

    use futures_util::{SinkExt, StreamExt};
    use tokio::net::TcpListener;
    use tokio::sync::oneshot;
    use tokio::task::JoinHandle;
    use tokio::time::{Instant, pause, resume};
    use tokio_tungstenite::accept_async;
    use tokio_tungstenite::tungstenite::Message;

    use super::{PushSocket, SILENCE_LIMIT};
    use crate::client::SyncError;
    use crate::wire::Push;

    thread_local! {
        /// How long the test's Machine slept. Each test has its own thread.
        static SLEPT: Cell<Duration> = const { Cell::new(Duration::ZERO) };
    }

    /// The clock the tests' sockets read a wake from.
    fn slept() -> Duration {
        SLEPT.get()
    }

    /// A socket to a stand-in server. The server sends nothing and reads
    /// nothing, so answers no ping, until it is told to answer; then it
    /// answers the next ping with a push and goes silent again.
    async fn opened() -> (PushSocket, oneshot::Sender<()>, JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("ws://{}", listener.local_addr().unwrap());
        let (answer, asked_to) = oneshot::channel::<()>();
        let server = tokio::spawn(async move {
            let (stream, _) = listener.accept().await.unwrap();
            let mut socket = accept_async(stream).await.unwrap();
            if asked_to.await.is_ok() {
                while let Some(Ok(message)) = socket.next().await {
                    if matches!(message, Message::Ping(_)) {
                        break;
                    }
                }
                let push = serde_json::to_string(&Push::SignedOut).unwrap();
                socket.send(Message::text(push)).await.unwrap();
            }
            std::future::pending::<()>().await;
        });
        let mut socket = PushSocket::connect(url, "token").await.ok().unwrap();
        socket.clock = slept;
        socket.slept = slept();
        (socket, answer, server)
    }

    /// Reads `socket` until it gives up, and says how long that took on
    /// tokio's clock, which runs ahead of the real one meanwhile.
    async fn given_up_after(socket: &mut PushSocket) -> Duration {
        pause();
        let started = Instant::now();
        let ended = socket.next().await;
        assert!(
            matches!(ended, Some(Err(SyncError::Unreachable { .. }))),
            "{ended:?}"
        );
        let after = started.elapsed();
        resume();
        after
    }

    #[tokio::test]
    async fn a_silent_server_is_given_up_on_after_the_silence_limit() {
        let (mut socket, _answer, _server) = opened().await;

        let after = given_up_after(&mut socket).await;

        assert!(
            after.abs_diff(SILENCE_LIMIT) < Duration::from_secs(1),
            "{after:?}"
        );
    }

    #[tokio::test]
    async fn a_silent_server_is_given_up_on_within_seconds_of_a_wake() {
        let (mut socket, _answer, _server) = opened().await;
        SLEPT.set(Duration::from_mins(2));

        let after = given_up_after(&mut socket).await;

        assert!(after <= Duration::from_secs(7), "{after:?}");
    }

    #[tokio::test]
    async fn a_server_that_answers_after_a_wake_gets_the_usual_silence_limit_again() {
        let (mut socket, answer, _server) = opened().await;
        SLEPT.set(Duration::from_mins(2));
        answer.send(()).unwrap();

        assert!(matches!(socket.next().await, Some(Ok(Push::SignedOut))));
        let after = given_up_after(&mut socket).await;

        assert!(
            after.abs_diff(SILENCE_LIMIT) < Duration::from_secs(1),
            "{after:?}"
        );
    }
}
