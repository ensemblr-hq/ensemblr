//! A Sync server on loopback, and the helpers that sign daemons in to it.
#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use concierge_client::{AccountEntry, Client};
use concierge_core::{EmailAddress, MachineId, SignInCode, TaskId};
use ensemblr_server::{
    AccountsConfig, Clock, Config, Mailer, RecordingMailer, RunningServer, SystemClock,
};
use ensemblr_sync::client::{ServerAddress, SyncClient};
use ensemblr_sync::wire::{MachineToken, PullRequest, SignInRequest, WireEvent};
use tempfile::TempDir;
use uuid::Uuid;

/// A Sync server on loopback, with its database in a directory of its own.
pub(crate) struct Server {
    running: Option<RunningServer>,
    /// What it started with, to start it again where it was.
    config: Config,
    clock: Arc<dyn Clock>,
    mailer: Arc<RecordingMailer>,
    /// The Recovery key each Account was made with, by its address, as the
    /// daemon that made it showed it (ADR 0098).
    recovery: Mutex<HashMap<String, String>>,
    directory: TempDir,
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
        let running = ensemblr_server::start_with_clock(
            config.clone(),
            Arc::clone(&mailer) as Arc<dyn Mailer>,
            Arc::clone(&clock),
        )
        .await
        .unwrap();
        let config = Config {
            listen: running.local_addr(),
            ..config
        };
        Self {
            running: Some(running),
            config,
            clock,
            mailer,
            recovery: Mutex::default(),
            directory,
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

    /// Starts the server again after [`Server::stop`], at the same address
    /// and with the same database, as when it comes back up.
    pub(crate) async fn restart(&mut self) {
        let running = ensemblr_server::start_with_clock(
            self.config.clone(),
            Arc::clone(&self.mailer) as Arc<dyn Mailer>,
            Arc::clone(&self.clock),
        )
        .await
        .unwrap();
        self.running = Some(running);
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
        let new_account = sent
            .signing_in
            .as_ref()
            .is_some_and(|pending| pending.new_account);
        let known = self.recovery_key(email);
        let status = match known.filter(|_| !new_account) {
            Some(recovery_key) => client
                .sign_in_account_with_key(self.code(email), recovery_key)
                .await
                .unwrap(),
            None => client.sign_in_account(self.code(email)).await.unwrap(),
        };
        // The Account signed in to last is the last one listed.
        let entry = status
            .accounts
            .last()
            .cloned()
            .unwrap_or_else(|| panic!("not signed in: {status:?}"));
        if new_account {
            let keys = client.account_keys().await.unwrap();
            let made = keys
                .iter()
                .find(|keys| keys.account == entry.account)
                .and_then(|keys| keys.recovery_key.clone())
                .expect("a new Account shows its Recovery key");
            self.recovery.lock().unwrap().insert(email.to_owned(), made);
            client.recovery_key_seen(entry.account).await.unwrap();
        }
        entry
    }

    /// The Recovery key the Account of `email` was made with, once a daemon
    /// signed in made it.
    pub(crate) fn recovery_key(&self, email: &str) -> Option<String> {
        self.recovery.lock().unwrap().get(email).cloned()
    }

    /// Signs the daemon behind `client` in as `email`, an Account that
    /// exists, without its Recovery key: the Machine is signed in, locked.
    pub(crate) async fn sign_in_locked(&self, client: &Client, email: &str) -> AccountEntry {
        client
            .send_account_code(self.address(), email.to_owned())
            .await
            .unwrap();
        let status = client.sign_in_account(self.code(email)).await.unwrap();
        status.accounts.last().cloned().unwrap()
    }

    /// The server's database, for reading what it holds.
    pub(crate) fn database(&self) -> std::path::PathBuf {
        self.directory.path().join("server.db")
    }

    /// The directory the server keeps blobs in, beside its database.
    pub(crate) fn blobs(&self) -> std::path::PathBuf {
        self.directory.path().join("blobs")
    }
}

/// The network between the daemons and a [`Server`], which stalls: the
/// shared one, which Ensemblr's tests use too (phase 16).
pub(crate) type Network = ensemblr_server::testing::Network;

/// A server clock set ahead of or behind the system's: the shared one.
pub(crate) type OffsetClock = ensemblr_server::testing::OffsetClock;

/// Accounts anyone can sign up for.
pub(crate) fn open() -> AccountsConfig {
    AccountsConfig::default()
}

/// Where a [`Network`] to the server reaches it.
impl From<&Server> for std::net::SocketAddr {
    fn from(server: &Server) -> Self {
        server.running().local_addr()
    }
}

/// A fresh Machine of an Account that only looks at what the server holds.
/// One sign-in serves every read: the server mails an address 5 codes in 15
/// minutes, which polling with a sign-in per read would use up.
pub(crate) struct Probe {
    client: SyncClient,
    token: MachineToken,
}

impl Probe {
    /// Signs a new Machine in to the Account of `email` on `server`.
    pub(crate) async fn sign_in(server: &Server, email: &str) -> Self {
        let client = SyncClient::new(ServerAddress::parse(&server.address()).unwrap());
        let address = EmailAddress::parse(email).unwrap();
        client.request_code(&address).await.unwrap();
        let code = SignInCode::parse(&server.code(email)).unwrap();
        let token = client
            .sign_in(&SignInRequest {
                email: address,
                code,
                machine: MachineId::from_uuid(Uuid::new_v4()),
                machine_name: "probe".to_owned(),
                new_account_keys: None,
            })
            .await
            .unwrap()
            .token;
        Self { client, token }
    }

    /// Every event the server holds, as a Machine of the Account that joins
    /// now is given them.
    async fn held(&self) -> Vec<WireEvent> {
        self.client
            .pull(
                &self.token,
                &PullRequest {
                    holds: Vec::new(),
                    shared_applied: None,
                    removed_after: None,
                },
            )
            .await
            .unwrap()
            .events
    }

    /// Every event the server holds with the scope `scope`.
    pub(crate) async fn held_under(&self, scope: Uuid) -> Vec<WireEvent> {
        let mut held = self.held().await;
        held.retain(|event| event.scope == Some(scope));
        held
    }

    /// Every event the server holds of `task`.
    pub(crate) async fn events_of(&self, task: TaskId) -> Vec<WireEvent> {
        let mut held = self.held().await;
        held.retain(|event| event.task == Some(task.uuid()));
        held
    }
}
