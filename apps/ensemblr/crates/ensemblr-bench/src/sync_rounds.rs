//! The load with sync running (phase 16): a Sync server in this process,
//! on loopback, the measured daemon signed in to an Account on it, and a
//! second daemon of the same Account pulling everything the first pushes.
//! The first claims each Workspace's lease as its Sessions change it, and
//! makes idle parts in the background once one goes idle, since another
//! Ensemblr Machine could take it.

use std::fmt;
use std::net::{Ipv4Addr, SocketAddr};
use std::path::Path;
use std::sync::Arc;

use ensemblr_client::Client;
use ensemblr_core::EmailAddress;
use ensemblr_server::{Config, RecordingMailer, RunningServer};

use crate::setup::Daemon;
use crate::{BenchError, Options};

/// The Account both daemons sign in to.
const EMAIL: &str = "bench@example.com";

/// The server and the daemon that pulls.
pub(crate) struct Synced {
    server: RunningServer,
    mailer: Arc<RecordingMailer>,
    puller: Option<Daemon>,
}

/// What the second daemon had received when the benchmark stopped it.
pub(crate) struct SyncSummary {
    pulled: usize,
    status: String,
}

impl fmt::Display for SyncSummary {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "sync: the second daemon pulled {} Workspaces and is {}",
            self.pulled, self.status
        )
    }
}

impl Synced {
    /// Starts the server with its database under `root/sync-server`, signs
    /// `client`'s daemon in to a new Account on it, and starts a second
    /// daemon under `root/puller` signed in to the same Account.
    ///
    /// # Errors
    ///
    /// A server that doesn't start, or a sign-in the daemons refuse.
    pub(crate) async fn start(
        options: &Options,
        root: &Path,
        client: &Client,
    ) -> Result<Self, BenchError> {
        let place = |name: &str| {
            let path = root.join(name);
            std::fs::create_dir_all(&path)
                .map_err(|error| BenchError::Setup(format!("{}: {error}", path.display())))?;
            Ok::<_, BenchError>(path)
        };
        let config = Config {
            listen: SocketAddr::from((Ipv4Addr::LOCALHOST, 0)),
            database: place("sync-server")?.join("concierge.db"),
            ..Config::default()
        };
        let mailer = Arc::new(RecordingMailer::new());
        let server = ensemblr_server::start(config, Arc::clone(&mailer) as _)
            .await
            .map_err(|error| BenchError::Setup(format!("the Sync server: {error}")))?;
        let mut synced = Self {
            server,
            mailer,
            puller: None,
        };
        let key = synced.sign_in(client, None).await?;
        let puller = Daemon::spawn(options, &place("puller")?, &[]).await?;
        synced.sign_in(&puller.client, key).await?;
        synced.puller = Some(puller);
        Ok(synced)
    }

    /// The client of the second daemon, once [`Self::start`] returned.
    #[cfg(target_os = "linux")]
    pub(crate) fn puller_client(&self) -> Option<&Client> {
        self.puller.as_ref().map(|puller| &puller.client)
    }

    /// Signs `client`'s daemon in to the Account, with `key` for one that
    /// exists: the new Account's Recovery key.
    async fn sign_in(
        &self,
        client: &Client,
        key: Option<String>,
    ) -> Result<Option<String>, BenchError> {
        let address = format!("http://{}", self.server.local_addr());
        let email = EmailAddress::parse(EMAIL)
            .map_err(|error| BenchError::Setup(format!("the bench's address: {error}")))?;
        let refused = |error| BenchError::Setup(format!("signing in to sync: {error}"));
        client
            .request_sign_in_code(address.clone(), email.clone())
            .await
            .map_err(refused)?;
        let code = self
            .mailer
            .last_code(&email)
            .ok_or_else(|| BenchError::Setup("the Sync server mailed no code".to_owned()))?;
        let signed_in = client
            .sign_in(address, email, code.as_str().to_owned(), key)
            .await
            .map_err(refused)?;
        Ok(signed_in.recovery_key)
    }

    /// Reads what the puller took in, then stops it and the server.
    ///
    /// # Errors
    ///
    /// A puller that pulled no Workspace, or one or a server that doesn't
    /// stop.
    pub(crate) async fn stop(mut self) -> Result<SyncSummary, BenchError> {
        let Some(puller_daemon) = self.puller.take() else {
            self.server
                .shutdown()
                .await
                .map_err(|error| BenchError::Run(format!("stopping the Sync server: {error}")))?;
            return Err(BenchError::Run(
                "the second daemon was already stopped".to_owned(),
            ));
        };
        let overview = puller_daemon
            .client
            .sync_overview(true)
            .await
            .map_err(|error| BenchError::Run(format!("the puller's sync: {error}")));
        let puller_stopped = puller_daemon.stop().await;
        let server_stopped = self
            .server
            .shutdown()
            .await
            .map_err(|error| BenchError::Run(format!("stopping the Sync server: {error}")));
        let overview = overview?;
        puller_stopped?;
        server_stopped?;
        let pulled = overview
            .workspaces
            .iter()
            .filter(|view| view.remote.is_some())
            .count();
        if pulled == 0 {
            return Err(BenchError::Run(
                "the second daemon pulled no Workspace: nothing synced".to_owned(),
            ));
        }
        Ok(SyncSummary {
            pulled,
            status: format!("{:?}", overview.status),
        })
    }
}
