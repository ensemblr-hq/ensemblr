//! A Sync server on loopback, and the helpers that sign daemons in to it.
#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use std::future::pending;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use concierge_client::{AccountEntry, Client};
use concierge_core::EmailAddress;
use concierge_server::{
    AccountsConfig, Clock, Config, Mailer, RecordingMailer, RunningServer, SystemClock,
};
use tempfile::TempDir;
use tokio::io::copy_bidirectional;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Notify;
use tokio::task::JoinHandle;

/// A Sync server on loopback, with its database in a directory of its own.
pub(crate) struct Server {
    running: Option<RunningServer>,
    mailer: Arc<RecordingMailer>,
    _directory: TempDir,
}

impl Server {
    /// A server that tells the time by the system's clock.
    pub(crate) async fn start(accounts: AccountsConfig) -> Self {
        Self::start_with_clock(accounts, Arc::new(SystemClock)).await
    }

    /// A server that tells the time by `clock`.
    pub(crate) async fn start_with_clock(accounts: AccountsConfig, clock: Arc<dyn Clock>) -> Self {
        let directory = tempfile::tempdir().unwrap();
        let config = Config {
            listen: "127.0.0.1:0".parse().unwrap(),
            database: directory.path().join("server.db"),
            accounts,
            push_interval: Duration::from_millis(200),
            ..Config::default()
        };
        let mailer = Arc::new(RecordingMailer::new());
        let running = concierge_server::start_with_clock(
            config,
            Arc::clone(&mailer) as Arc<dyn Mailer>,
            clock,
        )
        .await
        .unwrap();
        Self {
            running: Some(running),
            mailer,
            _directory: directory,
        }
    }

    pub(crate) fn address(&self) -> String {
        format!("http://{}", self.running().local_addr())
    }

    fn running(&self) -> &RunningServer {
        self.running.as_ref().expect("a server that still runs")
    }

    /// Ends the turn leases that have run out by the server's clock, as its
    /// sweep does every few seconds.
    pub(crate) async fn sweep_turns(&self) {
        self.running().sweep_turns().await;
    }

    /// Stops the server, as when it goes down or the network to it does:
    /// what the daemons ask it from now on isn't answered.
    pub(crate) async fn stop(&mut self) {
        let running = self.running.take().expect("a server that still runs");
        running.shutdown().await.unwrap();
    }

    /// The last code mailed to `email`.
    pub(crate) fn code(&self, email: &str) -> String {
        self.mailer
            .last_code(&EmailAddress::parse(email).unwrap())
            .unwrap()
            .as_str()
            .to_owned()
    }

    /// Signs the daemon behind `client` in as `email`.
    pub(crate) async fn sign_in(&self, client: &Client, email: &str) -> AccountEntry {
        self.sign_in_at(client, self.address(), email).await
    }

    /// Signs the daemon behind `client` in as `email`, reaching the server
    /// at `address`.
    pub(crate) async fn sign_in_at(
        &self,
        client: &Client,
        address: String,
        email: &str,
    ) -> AccountEntry {
        let sent = client
            .send_account_code(address, email.to_owned())
            .await
            .unwrap();
        assert!(sent.signing_in.is_some(), "{sent:?}");
        let status = client.sign_in_account(self.code(email)).await.unwrap();
        // The Account signed in to last is the last one listed.
        status
            .accounts
            .last()
            .cloned()
            .unwrap_or_else(|| panic!("not signed in: {status:?}"))
    }
}

/// Accounts anyone can sign up for.
pub(crate) fn open() -> AccountsConfig {
    AccountsConfig::default()
}

/// A server clock that runs with the system's and can be set ahead or
/// behind it, unlike [`concierge_server::ManualClock`], which only moves
/// forward. A server behind its Machines refuses their events.
#[derive(Debug, Default)]
pub(crate) struct OffsetClock {
    offset_millis: AtomicI64,
}

impl OffsetClock {
    /// Moves the clock to `seconds` from the system's, negative for behind.
    pub(crate) fn set_offset(&self, seconds: i64) {
        self.offset_millis.store(seconds * 1000, Ordering::SeqCst);
    }
}

impl Clock for OffsetClock {
    fn now(&self) -> i64 {
        let system = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| {
                i64::try_from(since.as_millis()).unwrap_or(i64::MAX)
            });
        system + self.offset_millis.load(Ordering::SeqCst)
    }
}

/// The network between the daemons and a [`Server`]: it passes what they
/// say along until it [stalls](Network::stall), and from then on takes what
/// they send and answers nothing, as a server that hangs does.
pub(crate) struct Network {
    address: String,
    stalled: Arc<AtomicBool>,
    stalling: Arc<Notify>,
    accepting: JoinHandle<()>,
}

impl Network {
    /// A network to `server`. Daemons that sign in at its address reach
    /// the server through it.
    pub(crate) async fn to(server: &Server) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let (stalled, stalling) = (Arc::new(AtomicBool::new(false)), Arc::new(Notify::new()));
        let target = server.running().local_addr();
        let accepting = tokio::spawn({
            let (stalled, stalling) = (Arc::clone(&stalled), Arc::clone(&stalling));
            async move {
                loop {
                    let Ok((incoming, _)) = listener.accept().await else {
                        return;
                    };
                    tokio::spawn(carry(
                        incoming,
                        target,
                        (Arc::clone(&stalled), Arc::clone(&stalling)),
                    ));
                }
            }
        });
        Self {
            address,
            stalled,
            stalling,
            accepting,
        }
    }

    /// Where daemons reach the server through this network.
    pub(crate) fn address(&self) -> String {
        self.address.clone()
    }

    /// The server stops answering, the connections already open included.
    pub(crate) fn stall(&self) {
        self.stalled.store(true, Ordering::SeqCst);
        self.stalling.notify_waiters();
    }
}

impl Drop for Network {
    fn drop(&mut self) {
        self.accepting.abort();
    }
}

/// Passes one connection to the server and back, until the network stalls;
/// then holds it open and says nothing.
async fn carry(
    mut incoming: TcpStream,
    target: std::net::SocketAddr,
    (stalled, stalling): (Arc<AtomicBool>, Arc<Notify>),
) {
    if stalled.load(Ordering::SeqCst) {
        pending::<()>().await;
    }
    let Ok(mut outgoing) = TcpStream::connect(target).await else {
        return;
    };
    // `notified` is made before the flag is read again, so a stall in
    // between isn't missed.
    let stall = stalling.notified();
    tokio::pin!(stall);
    stall.as_mut().enable();
    if stalled.load(Ordering::SeqCst) {
        pending::<()>().await;
    }
    tokio::select! {
        _ = copy_bidirectional(&mut incoming, &mut outgoing) => {}
        () = &mut stall => pending::<()>().await,
    }
}
