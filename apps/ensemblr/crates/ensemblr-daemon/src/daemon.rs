//! The daemon as a whole: its state, and the socket its clients connect
//! to (as Concierge's `daemon.rs`).

use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use ensemblr_core::paths::{self, Isolation, Places};
use ensemblr_protocol::places;
use tokio::sync::watch;
use tokio::task::JoinHandle;
use tokio::time::{Instant, timeout, timeout_at};

use crate::config::Config;
use crate::connection::{self, Server};
use crate::outbox::ConnectionId;
use crate::shared::{Shared, StartError};
use ensemblr_socket::local::{DataLock, Listening, SocketLock};

/// How long a stopping daemon waits for its connections to end. A client
/// that stopped reading with its queue full holds its connection forever;
/// past this the daemon drops it.
const CONNECTIONS_GRACE: Duration = Duration::from_secs(2);

/// How long work that is winding down has to let go of the store before the
/// tasks still holding it are dropped, and the least its close is given.
const STORE_RELEASE_GRACE: Duration = Duration::from_secs(1);

/// How long a stopping daemon waits for what it started to stop: the
/// Sessions, their timeline entries, setup scripts and terminals, which
/// alone may take `STOP_GRACE` and a kill.
const CLOSE_GRACE: Duration = Duration::from_secs(10);

/// Time to flush timeline entries. The two connection waits (2 s each),
/// closing work (10 s), this flush (6 s), store release (1 s), and runtime
/// exit (1 s) are budgeted for 22 s of the service manager's 30 s. A store
/// held longer than this loses the rows still waiting.
pub(crate) const STORE_GRACE: Duration = Duration::from_secs(6);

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
        let lock = SocketLock::take(&socket)?;
        let database = config.places.database();
        let (shared, listener) = tokio::task::spawn_blocking(move || {
            fs::create_dir_all(&config.places.data_dir).map_err(|source| {
                StartError::Directory {
                    path: config.places.data_dir.clone(),
                    source,
                }
            })?;
            let data_lock = DataLock::take(&config.places.data_dir)?;
            open_and_confirm(config, &stopping, (data_lock, lock))
        })
        .await
        .map_err(|error| StartError::Store {
            path: database,
            source: Box::new(error),
        })??;
        {
            let weak = Arc::downgrade(&shared);
            let task = tokio::spawn(async move {
                let Some(shared) = weak.upgrade() else {
                    return;
                };
                if shared.config.harnesses {
                    crate::spawn::refresh_login_environment(&shared.config).await;
                }
                crate::forge::refresh_hosts(&shared).await;
            });
            shared.state.keep_task(task.abort_handle());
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
        #[cfg(target_os = "linux")]
        {
            let shared = Arc::clone(&shared);
            tokio::task::spawn_blocking(move || {
                crate::appimage_cleanup::sweep(&shared.config.places);
            });
        }
        crate::fleet::start(&shared, server).await;
        crate::memory::import::start(&shared);
        tracing::info!(socket = %socket.display(), "listening");
        Ok(Self {
            shared,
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

    /// Replaces the clock the automation engine reads, so an integration test
    /// moves time without waiting for it. Nothing else calls it.
    ///
    /// # Arguments
    ///
    /// * `now` - the time, in milliseconds since the Unix epoch.
    #[doc(hidden)]
    pub fn set_automation_clock(&self, now: impl Fn() -> i64 + Send + Sync + 'static) {
        self.shared.automations.set_clock(now);
    }

    /// Runs one engine tick at `now`, as the engine's own loop does every half
    /// minute, so an integration test fires what is due without waiting. Nothing
    /// else calls it.
    ///
    /// # Arguments
    ///
    /// * `now` - the time, in milliseconds since the Unix epoch.
    #[doc(hidden)]
    pub async fn tick_automations(&self, now: i64) {
        crate::automation::engine::tick_once(&self.shared, now).await;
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

    /// Shuts down with a grace period for closing and another for flushing
    /// the timeline. Aborting the acceptor also drops its connections.
    /// Releases the locks after socket cleanup and returns the number of
    /// timeline entries the store didn't take.
    async fn shutdown_within(mut self, close_grace: Duration, store_grace: Duration) -> usize {
        tracing::info!("shutting down");
        self.shared.updates.stop();
        self.stopping.send_replace(true);
        self.shared.integrations.forge_issues.release();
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
                self.acceptor.abort();
            }
        }
        crate::fleet::stop(&self.shared, CONNECTIONS_GRACE).await;
        crate::sessions::record_held_ends(&self.shared).await;
        let shared = Arc::clone(&self.shared);
        let close_by = Instant::now() + close_grace;
        let closing = tokio::task::spawn_blocking(move || shared.close_owned());
        match timeout_at(close_by, closing).await {
            Ok(Ok(())) => {}
            Ok(Err(error)) => tracing::error!(%error, "stopping what the daemon started failed"),
            Err(_) => tracing::warn!(
                grace = ?close_grace,
                "what the daemon started didn't stop in time; writing the timeline anyway"
            ),
        }
        let lost = self.flush_timeline(store_grace).await;
        release_store(self.shared, close_by).await;
        lost
    }

    /// Writes the timeline entries still waiting, whatever closing got to:
    /// it may have run out of time before the Sessions' entries, or a
    /// Harness may have sent more since. Returns the number of entries left.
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
    locks: (DataLock, SocketLock),
) -> Result<(Arc<Shared>, Listening), StartError> {
    let (shared, listener) = Shared::open_for_start(config, stopping, locks)?;
    crate::ops::started(&shared);
    Ok((shared, listener))
}

/// Closes the store of `shared` off the runtime, once it is the only owner.
/// Another owner has [`STORE_RELEASE_GRACE`] to finish; the detached tasks
/// are then dropped. The wait ends at `close_by` or after that grace,
/// whichever is later, and an owner still there keeps the locks.
///
/// The close is waited for that long because only the disk holds it up: one
/// left running would still hold the locks after the shutdown returned. Taking
/// the last owner is atomic: a weak upgrade cannot race a separate count check.
async fn release_store(shared: Arc<Shared>, close_by: Instant) {
    let owners_by = Instant::now() + STORE_RELEASE_GRACE;
    let until = close_by.max(owners_by);
    let closed = tokio::task::spawn_blocking(move || {
        wait_for_owners(&shared, owners_by);
        shared.tasks.end();
        let mut remaining = shared;
        loop {
            match Arc::try_unwrap(remaining) {
                Ok(shared) => {
                    drop(shared);
                    return true;
                }
                Err(shared) => {
                    if Instant::now() >= until {
                        return false;
                    }
                    remaining = shared;
                    std::thread::sleep(Duration::from_millis(10));
                }
            }
        }
    });
    if !matches!(timeout_at(until, closed).await, Ok(Ok(true))) {
        tracing::warn!("the store did not close within its shutdown grace");
    }
}

/// Blocks the thread until `shared` has no other owner, or until `deadline`.
fn wait_for_owners(shared: &Arc<Shared>, deadline: Instant) {
    while Arc::strong_count(shared) > 1 && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Accepts local clients from `listener` for `server` until shutdown, then waits
/// for their connections to close. Backs off on errors such as descriptor exhaustion.
/// A process an agent started gets `agent_process` and nothing else (ADR 0237).
async fn accept(listener: Listening, server: Server) {
    let stopping = server.stopping.clone();
    let mut next = 0;
    listener
        .accept_until(stopping, "connection", move |stream, pid| {
            next += 1;
            connection::serve_local(stream, server.clone(), ConnectionId(next), pid)
        })
        .await;
}

#[cfg(test)]
mod tests;
