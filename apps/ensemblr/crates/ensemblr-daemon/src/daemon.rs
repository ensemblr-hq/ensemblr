//! The daemon as a whole: its state, and the socket its clients connect
//! to (as Concierge's `daemon.rs`).

use std::fs::{self, File};
use std::io::ErrorKind;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use ensemblr_core::paths;
use ensemblr_protocol::places;
use tokio::net::UnixListener;
use tokio::sync::watch;
use tokio::task::{JoinHandle, JoinSet};
use tokio::time::sleep;

use crate::config::Config;
use crate::connection::{self, Server};
use crate::outbox::ConnectionId;
use crate::shared::{Shared, StartError};
use crate::socket;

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
}

impl Daemon {
    /// Starts the daemon on `config`: refuses a place that is Ensemblr
    /// 0.2's or Concierge's, takes the socket's lock, opens its state, and
    /// listens on its socket. Call it inside a tokio runtime.
    ///
    /// # Errors
    ///
    /// [`StartError`]: [`StartError::InUse`] when another daemon holds the
    /// socket.
    pub async fn start(config: Config) -> Result<Self, StartError> {
        if let Some(home) = places::home()
            && let Some(path) = paths::forbidden(&config.places, &home)
        {
            return Err(StartError::Forbidden { path });
        }
        let socket = config.places.socket.clone();
        // Before the state: a second daemon never opens the store.
        let lock = socket::lock(&socket)?;
        let database = config.places.database();
        // Opening folds the whole log: off the runtime's workers.
        let shared = tokio::task::spawn_blocking(move || Shared::open(config))
            .await
            .map_err(|error| StartError::Store {
                path: database,
                source: Box::new(error),
            })??;
        let listener = match socket::listen(&socket) {
            Ok(listener) => listener,
            Err(error) => {
                shared.close();
                return Err(error);
            }
        };
        let (stopping, stopping_receiver) = watch::channel(false);
        let stop = Arc::new(watch::channel(false).0);
        let server = Server {
            shared: Arc::clone(&shared),
            stop: Arc::clone(&stop),
            stopping: stopping_receiver,
        };
        let acceptor = tokio::spawn(accept(listener, server));
        tracing::info!(socket = %socket.display(), "listening");
        Ok(Self {
            shared,
            lock,
            stop,
            stopping,
            acceptor,
        })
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

    /// Stops listening, ends every connection, stops what it started, and
    /// removes the socket.
    pub async fn shutdown(self) {
        tracing::info!("shutting down");
        self.stopping.send_replace(true);
        if let Err(error) = self.acceptor.await {
            tracing::warn!(%error, "the connection acceptor failed");
        }
        self.shared.close();
        let socket = &self.shared.config.places.socket;
        match fs::remove_file(socket) {
            Ok(()) => {}
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => {
                tracing::warn!(%error, socket = %socket.display(), "couldn't remove the socket");
            }
        }
        // Last, so a daemon that starts next finds the socket gone.
        drop(self.lock);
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
                    connections.spawn(connection::serve(stream, server.clone(), ConnectionId(next)));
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
