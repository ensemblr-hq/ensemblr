//! Starting and stopping the server.

use std::io;
use std::net::SocketAddr;
use std::sync::Arc;

use tokio::net::TcpListener;
use tokio::sync::oneshot;
use tokio::task::JoinHandle;

use crate::api::{AppState, Shared, router, sweep_turns, sweep_until_stopped};
use crate::blobs::BlobFiles;
use crate::clock::{Clock, SystemClock};
use crate::config::{Config, ConfigError};
use crate::hub::Hub;
use crate::mail::Mailer;
use crate::rate::RateLimits;
use crate::secret::CodeKey;
use crate::store::{Store, StoreError};
use crate::uploads::Uploads;

/// Why the server couldn't start.
#[derive(Debug, thiserror::Error)]
pub enum StartError {
    /// The config doesn't make sense.
    #[error(transparent)]
    Config(#[from] ConfigError),
    /// The database couldn't be opened.
    #[error(transparent)]
    Store(#[from] StoreError),
    /// The address couldn't be listened on.
    #[error("couldn't listen on {address}: {source}")]
    Listen {
        /// The address.
        address: SocketAddr,
        /// Why.
        source: io::Error,
    },
    /// The operating system gave no randomness for the key codes are
    /// hashed with.
    #[error("{0}")]
    Randomness(String),
}

/// The server failed while it ran.
#[derive(Debug, thiserror::Error)]
#[error("the server stopped with an error: {0}")]
pub struct ServeError(io::Error);

/// A server that is serving, until [`RunningServer::shutdown`] or until it
/// is dropped.
#[derive(Debug)]
pub struct RunningServer {
    address: SocketAddr,
    pub(crate) hub: Arc<Hub>,
    state: AppState,
    stop: Option<oneshot::Sender<()>>,
    task: Option<JoinHandle<io::Result<()>>>,
    sweeper: Option<JoinHandle<()>>,
}

/// Starts a server with `config`, mailing codes with `mailer`.
///
/// # Errors
///
/// [`StartError`] when the config doesn't make sense, the database can't
/// be opened or the address can't be listened on.
pub async fn start(config: Config, mailer: Arc<dyn Mailer>) -> Result<RunningServer, StartError> {
    start_with_clock(config, mailer, Arc::new(SystemClock)).await
}

/// Starts a server as [`start`] does, telling the time by `clock`, which
/// lets tests expire codes without waiting.
///
/// # Errors
///
/// As [`start`].
pub async fn start_with_clock(
    config: Config,
    mailer: Arc<dyn Mailer>,
    clock: Arc<dyn Clock>,
) -> Result<RunningServer, StartError> {
    config.validate()?;
    let code_key = CodeKey::new().map_err(|error| StartError::Randomness(error.to_string()))?;
    // Opening blocks, but only once and briefly, before anything is served.
    // Only the server makes the database and migrates it; the CLI doesn't.
    let store = Store::open_for_serving(&config.database)?;
    let listener = TcpListener::bind(config.listen)
        .await
        .map_err(|source| StartError::Listen {
            address: config.listen,
            source,
        })?;
    let address = listener.local_addr().map_err(|source| StartError::Listen {
        address: config.listen,
        source,
    })?;
    let hub = Arc::new(Hub::default());
    let limits =
        RateLimits::new(usize::try_from(config.mail.max_codes_per_hour).unwrap_or(usize::MAX));
    let turn_sweep = config.turn_sweep;
    let blobs = BlobFiles::beside(&config.database);
    // An upload the last run died in the middle of left its file behind.
    blobs
        .remove_partials()
        .map_err(|source| StoreError::Blobs {
            path: blobs.root().to_owned(),
            source,
        })?;
    // So did a file whose row went before its upload finished, or whose
    // removal failed.
    // A sweep that fails is tried again at the next start.
    match blobs.remove_unrecorded(|account, hash| {
        store
            .blob_size(account, hash)
            .map_or(true, |size| size.is_some())
    }) {
        Ok(0) => {}
        Ok(swept) => tracing::info!(swept, "removed blob files that nothing records"),
        Err(error) => tracing::warn!(%error, "couldn't sweep the blob files nothing records"),
    }
    let state = AppState::new(Shared {
        blobs,
        uploads: Uploads::default(),
        batches: Uploads::default(),
        bodies: tokio::sync::Semaphore::new(crate::uploads::MAX_BODIES_ON_SERVER),
        documents: Arc::new(tokio::sync::Semaphore::new(
            crate::web::MAX_DOCUMENTS_ON_SERVER,
        )),
        document_readers: crate::web::files::Readers::default(),
        config,
        store: Arc::new(store),
        mailer,
        clock,
        limits,
        hub: Arc::clone(&hub),
        code_key,
    });
    let app = router(state.clone());
    let sweeper = turn_sweep.map(|every| tokio::spawn(sweep_until_stopped(state.clone(), every)));
    let (stop, stopped) = oneshot::channel::<()>();
    let serving = axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(async move {
        // A dropped sender stops the server as well as a sent one.
        let _ = stopped.await;
    });
    let task = tokio::spawn(async move { serving.await });
    tracing::info!(%address, "the Sync server is listening");
    Ok(RunningServer {
        address,
        hub,
        state,
        stop: Some(stop),
        task: Some(task),
        sweeper,
    })
}

impl RunningServer {
    /// The address it listens on, with the port the system picked if the
    /// config asked for port 0.
    #[must_use]
    pub const fn local_addr(&self) -> SocketAddr {
        self.address
    }

    /// Ends the turn leases that have run out by the server's clock and
    /// tells the Machines concerned, as the sweep that runs every few
    /// seconds does. Tests that move the clock call it instead of waiting.
    pub async fn sweep_turns(&self) {
        sweep_turns(&self.state).await;
    }

    /// Closes every push socket, stops taking requests and the sweep of
    /// turns, and waits for the requests in flight.
    ///
    /// # Errors
    ///
    /// [`ServeError`] when serving had failed.
    pub async fn shutdown(mut self) -> Result<(), ServeError> {
        self.hub.stop();
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }
        if let Some(sweeper) = self.sweeper.take() {
            let _ = sweeper.await;
        }
        match self.task.take() {
            Some(task) => match task.await {
                Ok(result) => result.map_err(ServeError),
                Err(error) => Err(ServeError(io::Error::other(error))),
            },
            None => Ok(()),
        }
    }
}

impl Drop for RunningServer {
    fn drop(&mut self) {
        self.hub.stop();
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }
    }
}
