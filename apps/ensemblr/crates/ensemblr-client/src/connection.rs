//! One connection to the daemon, on `ensemblr-socket`'s [`Connection`]:
//! this client's dial, its handshake and its errors (ADR 0204).

use ensemblr_host::awake::SLEEP;
use ensemblr_protocol::frame::{read_message, write_message};
use ensemblr_protocol::handshake::{AGENT_PROCESS, HANDSHAKE_TIMEOUT, Hello, HelloReply};
use ensemblr_protocol::{
    ClientFrame, Failure, Outcome, PROTOCOL_VERSION, Request, RequestId, Response, ServerFrame,
    Update,
};
use ensemblr_socket::{CallError, Incoming, Protocol, Pulse};
use std::pin::pin;
use std::time::Duration;
use tokio::time::timeout;

use crate::dial::{Dial, DialError, Reader, Writer};
use crate::error::ClientError;

/// Asks a daemon on another Machine for a sign of life. The two waits
/// together keep a Machine that fell asleep from counting as connected for
/// more than 45 seconds (PS-527). Once this Machine woke from a sleep, the
/// daemon is asked at once and has 3 seconds (ADR 0334). `Status` is the
/// smallest request every daemon of this protocol version answers.
const PULSE: Pulse<Wire> = Pulse {
    quiet: Duration::from_secs(15),
    patience: Duration::from_secs(25),
    ask: || Request::Status,
    woken: Duration::from_secs(3),
    slept: ensemblr_host::awake::slept,
};

/// How often a connection being opened to another Machine looks for a wake.
const WAKE_STEP: Duration = Duration::from_secs(1);

/// Ensemblr's protocol, as `ensemblr-socket` carries it.
pub(crate) enum Wire {}

/// An owned subscription on this protocol.
pub(crate) type Live = ensemblr_socket::Live<Wire>;

impl Protocol for Wire {
    type Request = Request;
    type Response = Response;
    type Failure = Failure;
    type Update = Update;
    type ClientFrame = ClientFrame;
    type ServerFrame = ServerFrame;

    fn frame(id: u64, request: Request) -> ClientFrame {
        ClientFrame {
            id: RequestId(id),
            request,
        }
    }

    fn unsubscribe(subscription: u64) -> Request {
        Request::Unsubscribe {
            subscription: RequestId(subscription),
        }
    }

    /// Routes `frame` to its response, update or terminal subscription failure.
    fn incoming(frame: ServerFrame) -> Incoming<Self> {
        match frame {
            ServerFrame::Response { id, outcome } => Incoming::Response {
                id: id.0,
                outcome: match outcome {
                    Outcome::Ok(response) => Ok(response),
                    Outcome::Err(failure) => Err(failure),
                },
            },
            ServerFrame::SubscriptionEnded { subscription } => Incoming::Ended {
                subscription: subscription.0,
                failure: Failure::Internal,
            },
            ServerFrame::Update {
                subscription,
                update,
            } => Incoming::Update {
                subscription: subscription.0,
                update,
            },
        }
    }

    fn unsendable() -> Failure {
        Failure::InvalidRequest {
            field: "request".to_owned(),
        }
    }
}

impl From<CallError<Failure>> for ClientError {
    fn from(error: CallError<Failure>) -> Self {
        match error {
            CallError::Disconnected => Self::Disconnected,
            CallError::Daemon(failure) => Self::Daemon(failure),
        }
    }
}

/// A connection that finished its handshake.
#[derive(Debug)]
pub(crate) struct Connection {
    /// The daemon's own version, from its welcome.
    daemon: String,
    socket: ensemblr_socket::Connection<Wire>,
}

impl Connection {
    /// Dials `route` and runs the handshake, introducing this client as
    /// `client`. A connection to another Machine ends once its daemon stays
    /// silent ([`PULSE`]).
    ///
    /// # Errors
    ///
    /// The route failed, or the daemon refused or timed out. A socket nobody
    /// answers is [`ClientError::Unreachable`], which `connect_or_start`
    /// matches on to start the daemon.
    pub(crate) async fn open(route: &dyn Dial, client: &str) -> Result<Self, ClientError> {
        Self::open_by(route, client, ensemblr_host::awake::slept).await
    }

    /// [`Self::open`] on the clock `slept`.
    ///
    /// # Remarks
    ///
    /// On a route to another Machine, a dial or handshake this Machine slept
    /// during starts over, whatever it came to: its timers stood still, its
    /// link is likely gone, and an answer read before the sleep proves
    /// nothing now (ADR 0334).
    async fn open_by(
        route: &dyn Dial,
        client: &str,
        slept: impl Fn() -> Duration,
    ) -> Result<Self, ClientError> {
        let watched = route.can_go_silent();
        let (reader, writer, daemon) = loop {
            let since = slept();
            let woke = || watched && slept().saturating_sub(since) >= SLEEP;
            let mut greeting = pin!(greet(route, client));
            let greeted = loop {
                match timeout(WAKE_STEP, greeting.as_mut()).await {
                    Err(_elapsed) if !woke() => {}
                    greeted => break greeted,
                }
            };
            match greeted {
                Ok(greeted) if !woke() => break greeted?,
                _ => tracing::debug!(
                    route = %route.describe(),
                    "the Machine slept while connecting, starting over"
                ),
            }
        };
        let socket = if watched {
            ensemblr_socket::Connection::start_watched(reader, writer, PULSE)
        } else {
            ensemblr_socket::Connection::start(reader, writer)
        };
        Ok(Self { daemon, socket })
    }

    /// The version of the daemon on the other end, as it said in its welcome.
    pub(crate) fn daemon_version(&self) -> &str {
        &self.daemon
    }

    /// Whether the connection has dropped.
    pub(crate) fn is_closed(&self) -> bool {
        self.socket.is_closed()
    }

    /// Resolves once the daemon has closed the connection.
    pub(crate) async fn ended(&self) {
        self.socket.ended().await;
    }

    /// Sends `request` and waits for its response.
    pub(crate) async fn request(&self, request: Request) -> Result<Response, ClientError> {
        Ok(self.socket.request(request).await?)
    }

    /// Sends the restart `request`, distinguishing dispatch rejection from a lost reply.
    pub(crate) async fn request_restart(&self, request: Request) -> Result<Response, ClientError> {
        let reply = self
            .socket
            .try_request(request)
            .map_err(|_| ClientError::NotSent)?;
        Ok(reply.await?)
    }

    /// Sends a request that opens a subscription, and waits for its
    /// response. The subscription's updates go to the receiver from the
    /// moment the request leaves, so none can slip past. Dropping the
    /// future after the request left ends the subscription again. `opened`
    /// projects its answer; an unexpected answer withdraws the route.
    /// Returns the owned route and projected state, or a client error.
    pub(crate) async fn subscribe<T>(
        &self,
        request: Request,
        opened: impl FnOnce(Response) -> Option<T>,
    ) -> Result<(Live, T), ClientError> {
        self.socket
            .subscribe_as(request, opened)
            .await?
            .ok_or(ClientError::Unexpected)
    }

    /// Sends `request`, hands each update the daemon pushes under its id
    /// to `each` while it runs, and waits for its response: a clone's log.
    pub(crate) async fn request_with_updates(
        &self,
        request: Request,
        each: impl FnMut(Update),
    ) -> Result<Response, ClientError> {
        Ok(self.socket.request_with_updates(request, each).await?)
    }
}

/// Dials `route` and runs the handshake as `client`. Returns the two halves
/// of the connection and the daemon's version, or why there is none.
async fn greet(route: &dyn Dial, client: &str) -> Result<(Reader, Writer, String), ClientError> {
    let (mut reader, mut writer) = route.dial().await.map_err(|error| match error {
        DialError::Socket { socket, source } => ClientError::Unreachable { socket, source },
        other => ClientError::Unroutable(other),
    })?;
    let daemon = timeout(
        HANDSHAKE_TIMEOUT,
        handshake(&mut reader, &mut writer, client),
    )
    .await
    .map_err(|_| ClientError::Handshake("it didn't answer the handshake in time".to_owned()))??;
    Ok((reader, writer, daemon))
}

/// Sends the named client's hello and returns the daemon version from its
/// welcome, or the handshake failure.
async fn handshake(
    reader: &mut Reader,
    writer: &mut Writer,
    client: &str,
) -> Result<String, ClientError> {
    write_message(writer, &Hello::new(client)).await?;
    match read_message(reader).await {
        Ok(Some(HelloReply::Welcome { daemon, .. })) => Ok(daemon),
        Ok(Some(HelloReply::Rejected { reason, .. })) if reason == AGENT_PROCESS => {
            Err(ClientError::AgentProcess)
        }
        Ok(Some(HelloReply::Rejected { protocol, reason })) => Err(ClientError::Incompatible {
            daemon: protocol,
            reason,
        }),
        Ok(None) => Err(ClientError::Handshake(
            "it hung up during the handshake".to_owned(),
        )),
        Err(error) => Err(ClientError::Handshake(format!(
            "its answer to protocol version {PROTOCOL_VERSION}'s hello didn't read: {error}"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::{Mutex, PoisonError};
    use std::time::Duration;

    use ensemblr_protocol::frame::{read_message, write_message};
    use ensemblr_protocol::handshake::{Hello, HelloReply};
    use tempfile::TempDir;
    use tokio::net::UnixListener;
    use tokio::time::{Instant, sleep};

    use super::Connection;
    use crate::dial::{Dial, Dialing, Reader, SocketDial, Writer};
    use crate::error::ClientError;

    /// Something listening on a socket that reads a hello and answers it
    /// with `reply`, or never answers when it's `None`.
    fn fake_daemon(reply: Option<HelloReply>) -> (TempDir, PathBuf) {
        let directory = tempfile::tempdir().unwrap();
        let socket = directory.path().join("daemon.sock");
        tokio::spawn(answer_hello(UnixListener::bind(&socket).unwrap(), reply));
        (directory, socket)
    }

    async fn answer_hello(listener: UnixListener, reply: Option<HelloReply>) {
        let mut stream = listener.accept().await.unwrap().0;
        let _hello: Option<Hello> = read_message(&mut stream).await.unwrap();
        let Some(reply) = reply else {
            return std::future::pending().await;
        };
        write_message(&mut stream, &reply).await.unwrap();
    }

    #[tokio::test]
    async fn a_daemon_on_another_version_says_why_it_refused() {
        let (_directory, socket) = fake_daemon(Some(HelloReply::Rejected {
            protocol: 99,
            reason: "protocol_mismatch".to_owned(),
        }));

        let error = Connection::open(&SocketDial { socket }, "test")
            .await
            .unwrap_err();

        assert!(
            matches!(&error, ClientError::Incompatible { daemon: 99, .. }),
            "{error:?}"
        );
        assert!(error.to_string().contains("protocol_mismatch"), "{error}");
        assert!(!error.is_transient());
    }

    #[tokio::test]
    async fn the_connection_keeps_the_version_the_daemon_welcomed_it_with() {
        let (_directory, socket) = fake_daemon(Some(HelloReply::Welcome {
            protocol: ensemblr_protocol::PROTOCOL_VERSION,
            daemon: "9.8.7".to_owned(),
        }));

        let connection = Connection::open(&SocketDial { socket }, "test")
            .await
            .unwrap();

        assert_eq!(connection.daemon_version(), "9.8.7");
    }

    #[tokio::test(start_paused = true)]
    async fn a_daemon_that_never_answers_the_handshake_is_given_up_on() {
        let (_directory, socket) = fake_daemon(None);

        let error = Connection::open(&SocketDial { socket }, "test")
            .await
            .unwrap_err();

        assert!(matches!(error, ClientError::Handshake(_)), "{error:?}");
    }

    #[tokio::test]
    async fn nothing_on_the_socket_means_the_daemon_isnt_running() {
        let directory = tempfile::tempdir().unwrap();

        let error = Connection::open(
            &SocketDial {
                socket: directory.path().join("daemon.sock"),
            },
            "test",
        )
        .await
        .unwrap_err();

        assert!(
            matches!(error, ClientError::Unreachable { .. }),
            "{error:?}"
        );
        assert!(error.is_transient());
    }

    /// What one dial of a [`Scripted`] route comes to.
    #[derive(Debug, Clone, Copy)]
    enum Reach {
        /// The dial never returns.
        Nothing,
        /// It connects, and the hello gets no answer.
        Silence,
        /// A daemon of this version welcomes the client.
        Welcome(&'static str),
        /// The same, after the Machine slept between hello and answer.
        WelcomeAfterSleep(&'static str),
        /// A daemon on another protocol version refuses.
        Refusal,
    }

    /// A route to daemons in memory on a clock the test drives.
    struct Scripted {
        /// What the dials come to, in order; the last one repeats.
        reaches: Vec<Reach>,
        /// How many dials were made.
        dials: Mutex<usize>,
        /// How long the Machine has slept, in seconds.
        slept: Arc<AtomicU64>,
        /// Whether the daemon can go silent.
        silent: bool,
    }

    impl Scripted {
        /// A route to another Machine whose dials come to `reaches`.
        fn new(reaches: impl Into<Vec<Reach>>) -> Self {
            Self {
                reaches: reaches.into(),
                dials: Mutex::default(),
                slept: Arc::default(),
                silent: true,
            }
        }

        /// How many dials were made.
        fn dials(&self) -> usize {
            *self.dials.lock().unwrap_or_else(PoisonError::into_inner)
        }

        /// Opens the route on its own clock and returns the daemon's version
        /// or why there is no connection.
        async fn open(&self) -> Result<String, ClientError> {
            let slept = || Duration::from_secs(self.slept.load(Ordering::SeqCst));
            let connection = Connection::open_by(self, "test", slept).await?;
            Ok(connection.daemon_version().to_owned())
        }

        /// Has the Machine sleep once `after` has passed.
        async fn sleeps_after(&self, after: Duration) {
            sleep(after).await;
            self.slept.fetch_add(600, Ordering::SeqCst);
        }
    }

    /// The daemon end of one dial: reads the hello and answers as `reach`
    /// says, moving `slept` for a sleep. Returns nothing; it never ends.
    async fn daemon(mut stream: tokio::io::DuplexStream, reach: Reach, slept: Arc<AtomicU64>) {
        let _hello: Option<Hello> = read_message(&mut stream).await.unwrap();
        let reply = match reach {
            Reach::Nothing | Reach::Silence => return std::future::pending().await,
            Reach::Welcome(daemon) => welcome(daemon),
            Reach::WelcomeAfterSleep(daemon) => {
                slept.fetch_add(600, Ordering::SeqCst);
                welcome(daemon)
            }
            Reach::Refusal => HelloReply::Rejected {
                protocol: 99,
                reason: "protocol_mismatch".to_owned(),
            },
        };
        write_message(&mut stream, &reply).await.unwrap();
        std::future::pending().await
    }

    /// The welcome of a daemon of version `daemon`.
    fn welcome(daemon: &str) -> HelloReply {
        HelloReply::Welcome {
            protocol: ensemblr_protocol::PROTOCOL_VERSION,
            daemon: daemon.to_owned(),
        }
    }

    impl Dial for Scripted {
        /// Dials the next daemon of the script.
        fn dial(&self) -> Dialing<'_> {
            let reach = {
                let mut dials = self.dials.lock().unwrap_or_else(PoisonError::into_inner);
                *dials += 1;
                self.reaches[(*dials - 1).min(self.reaches.len() - 1)]
            };
            Box::pin(async move {
                if matches!(reach, Reach::Nothing) {
                    std::future::pending::<()>().await;
                }
                let (client, server) = tokio::io::duplex(1024);
                tokio::spawn(daemon(server, reach, self.slept.clone()));
                let (reader, writer) = tokio::io::split(client);
                Ok((Box::new(reader) as Reader, Box::new(writer) as Writer))
            })
        }

        /// A name for errors and logs.
        fn describe(&self) -> String {
            "scripted".to_owned()
        }

        /// Whether the script says the daemon can go silent.
        fn can_go_silent(&self) -> bool {
            self.silent
        }
    }

    #[tokio::test(start_paused = true)]
    async fn a_dial_a_sleep_fell_into_starts_over() {
        let route = Scripted::new([Reach::Nothing, Reach::Welcome("fresh")]);
        let started = Instant::now();

        let (daemon, ()) = tokio::join!(
            route.open(),
            route.sleeps_after(Duration::from_millis(3_500))
        );

        assert_eq!(daemon.unwrap(), "fresh");
        assert_eq!(route.dials(), 2);
        assert_eq!(started.elapsed(), Duration::from_secs(4));
    }

    #[tokio::test(start_paused = true)]
    async fn a_handshake_a_sleep_fell_into_starts_over_without_waiting_it_out() {
        let route = Scripted::new([Reach::Silence, Reach::Welcome("fresh")]);
        let started = Instant::now();

        let (daemon, ()) = tokio::join!(
            route.open(),
            route.sleeps_after(Duration::from_millis(1_500))
        );

        assert_eq!(daemon.unwrap(), "fresh");
        assert_eq!(started.elapsed(), Duration::from_secs(2));
    }

    #[tokio::test(start_paused = true)]
    async fn a_welcome_read_right_after_a_sleep_is_not_trusted() {
        let route = Scripted::new([Reach::WelcomeAfterSleep("stale"), Reach::Welcome("fresh")]);

        assert_eq!(route.open().await.unwrap(), "fresh");
        assert_eq!(route.dials(), 2);
    }

    #[tokio::test(start_paused = true)]
    async fn this_machine_s_daemon_is_not_dialed_twice_for_a_sleep() {
        let route = Scripted {
            silent: false,
            ..Scripted::new([Reach::WelcomeAfterSleep("local")])
        };

        assert_eq!(route.open().await.unwrap(), "local");
        assert_eq!(route.dials(), 1);
    }

    #[tokio::test(start_paused = true)]
    async fn a_refusal_no_sleep_fell_into_is_the_answer() {
        let route = Scripted::new([Reach::Refusal]);

        let error = route.open().await.unwrap_err();

        assert!(
            matches!(error, ClientError::Incompatible { daemon: 99, .. }),
            "{error:?}"
        );
        assert_eq!(route.dials(), 1);
    }
}
