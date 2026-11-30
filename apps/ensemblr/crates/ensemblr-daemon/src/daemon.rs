//! The daemon as a whole: its state, and the socket its clients connect
//! to (as Concierge's `daemon.rs`).

use std::fs::{self, File};
use std::io::ErrorKind;
use std::path::Path;
use std::sync::Arc;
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
    /// Set once a client asks the daemon to stop.
    stop: Arc<watch::Sender<bool>>,
    /// Tells the acceptor and every connection to end.
    stopping: watch::Sender<bool>,
    acceptor: JoinHandle<()>,
    updates: Option<JoinHandle<()>>,
}

impl Daemon {
    /// Starts the daemon on `config`: refuses a place that is Concierge's, or,
    /// under [`Isolation::Scratch`], the installed app's, takes the socket's lock, opens its state, and
    /// listens on its socket. Call it inside a tokio runtime.
    ///
    /// # Errors
    ///
    /// [`StartError`]: [`StartError::InUse`] when another daemon holds the
    /// socket.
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
        let (shared, listener, lock) = tokio::task::spawn_blocking(move || {
            let (shared, listener) = open_and_confirm(config, &stopping)?;
            Ok::<_, StartError>((shared, listener, lock))
        })
        .await
        .map_err(|error| StartError::Store {
            path: database,
            source: Box::new(error),
        })??;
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
        let updates = shared.updates.spawn(stopping.subscribe());
        crate::fleet::start(&shared, server).await;
        tracing::info!(socket = %socket.display(), "listening");
        Ok(Self {
            shared,
            lock,
            stop,
            stopping,
            acceptor,
            updates,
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

    /// Waits for an installed update to be ready to relaunch.
    pub async fn update_restart_due(&self) {
        self.shared.updates.restart_due().await;
    }

    /// Cancels pending updates and returns a committed handoff to perform after shutdown.
    pub async fn finish_update_on_shutdown(&self) -> Option<ensemblr_update::daemon::Relaunch> {
        self.shared.updates.stop_and_relaunch().await
    }

    /// Stops listening, ends every connection, stops what it started
    /// within [`CLOSE_GRACE`], writes the timeline entries still waiting
    /// within [`STORE_GRACE`], and removes the socket.
    pub async fn shutdown(self) {
        let _lost = self.shutdown_within(CLOSE_GRACE, STORE_GRACE).await;
    }

    /// [`Daemon::shutdown`] with its two graces → how many timeline
    /// entries the store didn't take.
    async fn shutdown_within(mut self, close_grace: Duration, store_grace: Duration) -> usize {
        tracing::info!("shutting down");
        self.shared.updates.stop();
        self.stopping.send_replace(true);
        if let Some(updates) = self.updates.take()
            && let Err(error) = updates.await
        {
            tracing::warn!(%error, "the update worker failed");
        }
        match timeout(CONNECTIONS_GRACE, &mut self.acceptor).await {
            Ok(Ok(())) => {}
            Ok(Err(error)) => tracing::warn!(%error, "the connection acceptor failed"),
            Err(_) => {
                tracing::warn!(
                    grace = ?CONNECTIONS_GRACE,
                    "a connection didn't end in time; dropping it"
                );
                // Its connections are in its JoinSet, which aborts them as
                // it drops.
                self.acceptor.abort();
            }
        }
        crate::fleet::stop(&self.shared, CONNECTIONS_GRACE).await;
        let shared = Arc::clone(&self.shared);
        let closing = tokio::task::spawn_blocking(move || shared.close());
        match timeout(close_grace, closing).await {
            Ok(Ok(())) => {}
            Ok(Err(error)) => tracing::error!(%error, "stopping what the daemon started failed"),
            Err(_) => tracing::warn!(
                grace = ?close_grace,
                "what the daemon started didn't stop in time; writing the timeline anyway"
            ),
        }
        let lost = self.flush_timeline(store_grace).await;
        let socket = &self.shared.config.places.socket;
        match fs::remove_file(socket) {
            Ok(()) => {}
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => {
                tracing::warn!(%error, socket = %socket.display(), "couldn't remove the socket");
            }
        }
        // Last, so a daemon that starts next finds the socket gone.
        socket::unlock(&self.lock);
        drop(self.lock);
        lost
    }

    /// Writes the timeline entries still waiting, whatever closing got to:
    /// it may have run out of time before the Sessions' entries, or a
    /// Harness may have sent more since → how many weren't written.
    async fn flush_timeline(&self, grace: Duration) -> usize {
        let shared = Arc::clone(&self.shared);
        let flushing =
            tokio::task::spawn_blocking(move || crate::sessions::flush_timeline(&shared));
        match timeout(grace, flushing).await {
            Ok(Ok(())) => 0,
            Ok(Err(error)) => {
                let lost = crate::sessions::timeline_waiting(&self.shared);
                tracing::error!(%error, entries = lost, "writing the last timeline entries failed");
                lost
            }
            Err(_) => {
                let lost = crate::sessions::timeline_waiting(&self.shared);
                tracing::error!(
                    grace = ?grace,
                    entries = lost,
                    "the store took no timeline entries in time; stopping without them, so they are lost"
                );
                lost
            }
        }
    }
}

/// Prepares the update under the caller's instance lock, opens the state
/// for `config`, then binds and confirms before starting lifecycle work.
///
/// # Errors
///
/// Returns a recovery, store, socket or update confirmation error.
fn open_and_confirm(
    config: Config,
    stopping: &watch::Receiver<bool>,
) -> Result<(Arc<Shared>, UnixListener), StartError> {
    let socket = config.places.socket.clone();
    let shared = Shared::open_for_start(config, stopping)?;
    let listener = socket::listen(&socket).inspect_err(|_| shared.live.stop())?;
    if let Err(error) = shared.updates.confirm_started() {
        drop(listener);
        shared.live.stop();
        if let Err(error) = fs::remove_file(&socket) {
            tracing::warn!(%error, "couldn't remove the daemon socket after failed update confirmation");
        }
        return Err(error.into());
    }
    crate::ops::started(&shared);
    Ok((shared, listener))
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
