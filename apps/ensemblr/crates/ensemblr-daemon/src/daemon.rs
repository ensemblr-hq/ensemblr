//! The daemon as a whole: its state, and the socket its clients connect
//! to (as Concierge's `daemon.rs`).

use std::fs::{self, File};
use std::io::ErrorKind;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use ensemblr_core::paths::{self, Isolation, Places};
use ensemblr_protocol::places;
use tokio::net::UnixListener;
use tokio::sync::watch;
use tokio::task::{JoinHandle, JoinSet};
use tokio::time::{sleep, timeout};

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

/// How long it then waits for the store to take the timeline entries still
/// waiting. Only a store that takes nothing for this long, a disk that
/// stopped answering, loses them, and the daemon says how many; a normal
/// stop never comes near it. With [`CONNECTIONS_GRACE`] and
/// [`CLOSE_GRACE`] it stays under the 30 s
/// the launchd agent and the systemd unit give a stop before they kill, so
/// the daemon is still there to say what it lost.
const STORE_GRACE: Duration = Duration::from_secs(15);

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
    /// The single-instance lock, held until the socket is gone.
    lock: File,
    /// The store's single-instance lock, held through shutdown.
    data_lock: File,
    /// Set once a client asks the daemon to stop.
    stop: Arc<watch::Sender<bool>>,
    /// Tells the acceptor and every connection to end.
    stopping: watch::Sender<bool>,
    acceptor: JoinHandle<()>,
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
        if let Some(home) = places::home()
            && let Some(path) = forbidden_places(&config.places, &home, &config.isolation)
        {
            return Err(StartError::Forbidden { path });
        }
        let socket = config.places.socket.clone();
        let lock = socket::lock(&socket)?;
        let database = config.places.database();
        let (shared, data_lock) = tokio::task::spawn_blocking(move || {
            let data_lock = socket::lock_data(&config.places.data_dir)?;
            Shared::open(config).map(|shared| (shared, data_lock))
        })
        .await
        .map_err(|error| StartError::Store {
            path: database,
            source: Box::new(error),
        })??;
        let listener = match socket::listen(&socket) {
            Ok(listener) => listener,
            Err(error) => {
                shared.close();
                finish_locks(shared, data_lock, lock, false).await;
                return Err(error);
            }
        };
        if shared.config.harnesses {
            let config = shared.config.clone();
            tokio::spawn(async move { crate::spawn::adopt_login_agent(&config).await });
        }
        let (stopping, stopping_receiver) = watch::channel(false);
        let stop = Arc::new(watch::channel(false).0);
        let server = Server {
            shared: Arc::clone(&shared),
            stop: Arc::clone(&stop),
            stopping: stopping_receiver,
        };
        let acceptor = tokio::spawn(accept(listener, server.clone()));
        crate::fleet::start(&shared, server).await;
        tracing::info!(socket = %socket.display(), "listening");
        Ok(Self {
            shared,
            lock,
            data_lock,
            stop,
            stopping,
            acceptor,
        })
    }

    /// Its state, for the in-crate tests of the Fleet.
    #[cfg(test)]
    pub(crate) fn shared(&self) -> &Arc<Shared> {
        &self.shared
    }

    /// The socket it listens on.
    #[must_use]
    pub fn socket(&self) -> &Path {
        &self.shared.config.places.socket
    }

    /// Resolves once a client has asked it to stop.
    pub async fn stopped(&self) {
        let mut asked = self.stop.subscribe();
        // The daemon holds the sender, so this ends only when asked.
        let _held = asked.wait_for(|asked| *asked).await;
    }

    /// Stops listening, ends every connection, stops what it started
    /// within [`CLOSE_GRACE`], writes the timeline entries still waiting
    /// within [`STORE_GRACE`], and removes the socket.
    pub async fn shutdown(self) {
        let _lost = self.shutdown_within(CLOSE_GRACE, STORE_GRACE).await;
    }

    /// Shuts down with a grace period for closing and another for flushing
    /// the timeline. Aborting the acceptor also drops its connections.
    /// Releases the locks after socket cleanup and returns the number of
    /// timeline entries the store didn't take.
    async fn shutdown_within(mut self, close_grace: Duration, store_grace: Duration) -> usize {
        tracing::info!("shutting down");
        self.stopping.send_replace(true);
        let accepted = timeout(CONNECTIONS_GRACE, &mut self.acceptor).await;
        match &accepted {
            Ok(Ok(())) => {}
            Ok(Err(error)) => tracing::warn!(%error, "the connection acceptor failed"),
            Err(_) => {
                tracing::warn!(
                    grace = ?CONNECTIONS_GRACE,
                    "a connection didn't end in time; dropping it"
                );
                self.acceptor.abort();
            }
        }
        let fleet_timed_out = crate::fleet::stop(&self.shared, CONNECTIONS_GRACE).await;
        let shared = Arc::clone(&self.shared);
        let closing = tokio::task::spawn_blocking(move || shared.close());
        let closed = timeout(close_grace, closing).await;
        match &closed {
            Ok(Ok(())) => {}
            Ok(Err(error)) => tracing::error!(%error, "stopping what the daemon started failed"),
            Err(_) => tracing::warn!(
                grace = ?close_grace,
                "what the daemon started didn't stop in time; writing the timeline anyway"
            ),
        }
        let (lost, flush_timed_out) = self.flush_timeline(store_grace).await;
        let socket = &self.shared.config.places.socket;
        match fs::remove_file(socket) {
            Ok(()) => {}
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => {
                tracing::warn!(%error, socket = %socket.display(), "couldn't remove the socket");
            }
        }
        finish_locks(
            self.shared,
            self.data_lock,
            self.lock,
            accepted.is_err() || fleet_timed_out || closed.is_err() || flush_timed_out,
        )
        .await;
        lost
    }

    /// Writes the timeline entries still waiting, whatever closing got to:
    /// it may have run out of time before the Sessions' entries, or a
    /// Harness may have sent more since. Returns the number left and whether it timed out.
    async fn flush_timeline(&self, grace: Duration) -> (usize, bool) {
        let shared = Arc::clone(&self.shared);
        let flushing =
            tokio::task::spawn_blocking(move || crate::sessions::flush_timeline(&shared));
        match timeout(grace, flushing).await {
            Ok(Ok(())) => (0, false),
            Ok(Err(error)) => {
                let lost = crate::sessions::timeline_waiting(&self.shared);
                tracing::error!(%error, entries = lost, "writing the last timeline entries failed");
                (lost, false)
            }
            Err(_) => {
                let lost = crate::sessions::timeline_waiting(&self.shared);
                tracing::error!(
                    grace = ?grace,
                    entries = lost,
                    "the store took no timeline entries in time; stopping without them, so they are lost"
                );
                (lost, true)
            }
        }
    }
}

/// Drops the store before releasing its data lock and then its socket lock.
/// Gives finishing tasks [`STORE_RELEASE_GRACE`] to drop their store references on an otherwise
/// clean stop. If work timed out or still owns the store, the OS releases both
/// locks at process exit.
async fn finish_locks(shared: Arc<Shared>, data_lock: File, lock: File, timed_out: bool) {
    if !timed_out {
        let _ = timeout(STORE_RELEASE_GRACE, async {
            while Arc::strong_count(&shared) > 1 {
                sleep(Duration::from_millis(10)).await;
            }
        })
        .await;
    }
    let shared = Arc::into_inner(shared);
    if timed_out || shared.is_none() {
        static EXIT_LOCKS: Mutex<Vec<(File, File)>> = Mutex::new(Vec::new());
        EXIT_LOCKS
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((data_lock, lock));
    } else {
        drop(shared);
        socket::unlock(&data_lock);
        socket::unlock(&lock);
    }
}

/// Accepts clients until shutdown, then waits for their connections to
/// close.
async fn accept(listener: UnixListener, server: Server) {
    let mut stopping = server.stopping.clone();
    let mut connections = JoinSet::new();
    let mut next = 0;
    loop {
        tokio::select! {
            accepted = listener.accept() => match accepted {
                Ok((stream, _)) => {
                    if !socket::is_same_user(&stream) {
                        tracing::warn!("refused a connection from another user");
                        continue;
                    }
                    next += 1;
                    let (reader, writer) = stream.into_split();
                    connections.spawn(connection::serve(
                        reader,
                        writer,
                        server.clone(),
                        ConnectionId(next),
                        Peer::Local,
                    ));
                }
                Err(error) => {
                    tracing::warn!(%error, "couldn't accept a connection");
                    // Out of file descriptors, say: don't spin.
                    sleep(Duration::from_millis(100)).await;
                }
            },
            Some(_) = connections.join_next(), if !connections.is_empty() => {}
            _ = stopping.changed() => break,
        }
    }
    drop(listener);
    while connections.join_next().await.is_some() {}
}

#[cfg(test)]
mod tests;
