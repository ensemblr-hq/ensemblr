//! The daemon as a whole: its state, and the socket its clients connect
//! to (as Concierge's `daemon.rs`).

use std::fs;
use std::io::ErrorKind;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use ensemblr_core::paths::{self, Isolation, Places};
use ensemblr_protocol::places;
use tokio::net::UnixListener;
use tokio::sync::watch;
use tokio::task::{JoinHandle, JoinSet};
use tokio::time::{Instant, sleep, timeout, timeout_at};

use crate::config::Config;
use crate::connection::{self, Peer, Server};
use crate::outbox::ConnectionId;
use crate::shared::{Shared, StartError};
use crate::socket;

/// How long a stopping daemon waits for its connections to end. A client
/// that stopped reading with its queue full holds its connection forever;
/// past this the daemon drops it.
const CONNECTIONS_GRACE: Duration = Duration::from_secs(2);

/// Time for cancelled or winding-down tasks to drop their references to the store.
const STORE_RELEASE_GRACE: Duration = Duration::from_secs(1);

/// How long a stopping daemon waits for what it started to stop: the
/// Sessions, their timeline entries, setup scripts and terminals, which
/// alone may take `STOP_GRACE` and a kill.
const CLOSE_GRACE: Duration = Duration::from_secs(10);

/// Time to flush timeline entries. The two connection waits (2 s each),
/// closing work (10 s), this flush (13 s), store release (1 s), and runtime
/// exit (1 s) are budgeted for 29 s of the service manager's 30 s.
const STORE_GRACE: Duration = Duration::from_secs(13);

/// A forbidden place by its written name or by the existing filesystem
/// objects that name resolves through.
pub(crate) fn forbidden_places(
    places: &Places,
    home: &Path,
    isolation: &Isolation,
) -> Option<std::path::PathBuf> {
    paths::forbidden(places, home, isolation)
        .or_else(|| paths::forbidden_resolved(places, home, isolation, places::physical))
}

/// A running daemon.
#[derive(Debug)]
pub struct Daemon {
    shared: Arc<Shared>,
    /// Set once a client asks the daemon to stop.
    stop: Arc<watch::Sender<bool>>,
    /// Tells the acceptor and every connection to end.
    stopping: watch::Sender<bool>,
    acceptor: JoinHandle<()>,
    updates: Option<JoinHandle<()>>,
}

impl Daemon {
    /// Starts the daemon on `config`: refuses a place that is Concierge's, or,
    /// under [`Isolation::Scratch`], the installed app's, then locks the socket
    /// and the data directory before opening the store and listening. If
    /// Harnesses are enabled, it loads the user's login shell asynchronously.
    /// Call it inside a tokio runtime.
    ///
    /// # Errors
    ///
    /// [`StartError`]: [`StartError::InUse`] when another daemon holds the
    /// socket, or [`StartError::DataInUse`] when it holds the data directory.
    pub async fn start(config: Config) -> Result<Self, StartError> {
        Self::start_with_shutdown(config, watch::channel(false).1).await
    }

    /// Starts the daemon on `config`, allowing `stopping` to cancel a deferred swap.
    ///
    /// # Errors
    ///
    /// Returns the same startup errors as [`Self::start`].
    pub async fn start_with_shutdown(
        config: Config,
        stopping: watch::Receiver<bool>,
    ) -> Result<Self, StartError> {
        if let Some(home) = places::home()
            && let Some(path) = forbidden_places(&config.places, &home, &config.isolation)
        {
            return Err(StartError::Forbidden { path });
        }
        let socket = config.places.socket.clone();
        let lock = socket::lock(&socket)?;
        let database = config.places.database();
        let (shared, listener) = tokio::task::spawn_blocking(move || {
            let data_lock = socket::lock_data(&config.places.data_dir)?;
            open_and_confirm(config, &stopping, (data_lock, lock))
