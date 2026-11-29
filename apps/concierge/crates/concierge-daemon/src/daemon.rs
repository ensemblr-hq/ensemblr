//! Starting and stopping the daemon.

use std::fs;
use std::io::{self, ErrorKind};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use concierge_store::StoreError;
use ensemblr_claude::{Cli, CliBackend};
use ensemblr_codex::CodexBackend;
use ensemblr_pi::PiBackend;
use tokio::sync::watch;
use tokio::task::{JoinHandle, JoinSet};
use tokio::time::{sleep, timeout};

use crate::automation::{self, WebhookListener};
use crate::computer_use::{self, Broker};
use crate::config::Config;
use crate::connection::{self, ConnectionId};
use crate::connectors;
use crate::diagnostics::Process;
use crate::layout::Layout;
use crate::leftovers;
use crate::registry::{Registry, Shared};
use crate::socket::{self, SocketError};
use crate::store::StoreHandle;
use crate::task::Sandboxing;

/// How long the store's thread gets to finish its last writes on shutdown.
const STORE_GRACE: Duration = Duration::from_secs(10);

/// Why the daemon couldn't start.
#[derive(Debug, thiserror::Error)]
pub enum StartError {
    /// An update requires relaunch before serving clients.
    #[error("the daemon is restarting after an application update")]
    UpdateRestart(ensemblr_update::daemon::Relaunch),
    /// The data directory can't be used.
    #[error("couldn't use the data directory {}", path.display())]
    Data {
        /// The directory.
        path: PathBuf,
        /// What went wrong.
        #[source]
        source: io::Error,
    },
    /// The socket couldn't be set up.
    #[error(transparent)]
    Socket(#[from] SocketError),
    /// The history database couldn't be opened.
    #[error("couldn't open the history database at {}", path.display())]
    Store {
        /// The database.
        path: PathBuf,
        /// What went wrong.
        #[source]
        source: StoreError,
    },
}

/// A running daemon: listening on its socket, serving clients and running
/// Tasks.
#[derive(Debug)]
pub struct Daemon {
    socket: PathBuf,
    /// Where `concierge-computer-use-mcp` reaches the daemon.
    computer_use_socket: PathBuf,
    /// Serves the Computer use socket.
    computer_use: JoinHandle<()>,
    registry: Arc<Registry>,
    shutdown: watch::Sender<bool>,
    acceptor: JoinHandle<()>,
    /// The trigger engine, which starts Runs when Triggers fire.
    triggers: JoinHandle<()>,
    /// The sync engine, which replicates the log through the Sync server.
    sync: JoinHandle<()>,
    /// Follows Ensemblr and takes its agents' messages, when the daemon
    /// has a control file to read (ADR 0124).
    ensemblr: Option<JoinHandle<()>>,
    updates: Option<JoinHandle<()>>,
    webhook: Option<SocketAddr>,
    store: thread::JoinHandle<()>,
    /// The locks on both sockets, held until shutdown has removed them.
    locks: [fs::File; 2],
}

impl Daemon {
    /// Opens the history store, makes the socket's directory private, and
    /// starts serving clients on `config.socket`. Call it inside a tokio
    /// runtime: the daemon's work runs on it.
    ///
    /// # Errors
    ///
    /// [`StartError::Data`] when the data directory isn't there,
    /// [`StartError::Store`] when the database can't be opened, and
    /// [`StartError::Socket`] when the socket can't be set up, for example
    /// because another daemon already runs on it.
    pub fn start(config: Config) -> Result<Self, StartError> {
        let ensemblr = config.ensemblr_places();
        // Resolved once, so every path under it is the one `claude` sees as
        // its working directory and the one the Scratch scan reports.
        let data = fs::canonicalize(&config.data).map_err(|source| StartError::Data {
            path: config.data.clone(),
            source,
        })?;
        let layout = Layout::new(data, config.home)
            .with_claude_config(config.cli.as_ref().and_then(Cli::config_directory))
            .with_trash(config.trash);
        // The socket first: until its lock is ours another daemon may run on
        // this data, and opening the store recovers its open Runs and turns.
        let listener = socket::listen(&config.socket)?;
        let socket_lock = listener.held_lock(&config.socket)?;
        let local_updates = crate::updates::LocalUpdates::load(
            config
                .sandbox_settings
                .as_deref()
                .and_then(Path::parent)
                .unwrap_or_else(|| layout.data()),
        );
        if let Some(relaunch) = local_updates.worker.prepare_start() {
            drop(listener);
            if let Err(error) = fs::remove_file(&config.socket) {
                tracing::warn!(%error, "couldn't remove the daemon socket before update restart");
            }
            return Err(StartError::UpdateRestart(relaunch));
        }
        let (store, store_thread) = open_store(&layout)?;
        let socket_directory = socket_directory(&config.socket);
        // Both only after `listen`: until the socket is ours, another daemon
        // may be running, and these are its. And both before any Task can
        // run, so no second `claude` starts on a session an old one still
        // writes.
        leftovers::sweep(&socket_directory);
        sweep_sandbox_sessions(&socket_directory);
        let ledger = Arc::new(leftovers::Ledger::new(&socket_directory));
        let computer_use_socket = socket_directory.join(computer_use::listener::SOCKET_NAME);
        let computer_use_listener = computer_use::listener::listen(&computer_use_socket)?;
        let computer_use_lock = computer_use_listener.held_lock(&computer_use_socket)?;
        let broker = Arc::new(Broker::new(
            config.computer_use,
            computer_use_socket.clone(),
        ));
        let sandboxing = Sandboxing {
            sandbox: config.sandbox,
            settings: config.sandbox_settings,
            socket_directory,
        };
        let webhook = if config.triggers.webhook {
            WebhookListener::bind(config.webhook_port)
        } else {
            WebhookListener::Off
        };
        let webhook_address = webhook.address();
        let codex = config
            .codex
            .map(|codex| CodexBackend::new(codex).with_ledger(Arc::clone(&ledger) as _));
        let pi = config.pi.map(|pi| {
            let pi_home = pi.home_directory(layout.home());
            PiBackend::new(pi, layout.pi_extension(), pi_home).with_ledger(Arc::clone(&ledger) as _)
        });
        let mut shared = Shared::new(
            store,
            config
                .cli
                .map(|cli| CliBackend::new(cli).with_ledger(ledger)),
            layout,
            config.notifier,
            sandboxing,
            // The port actually bound, when 0 asked for any.
            webhook_address.map_or(config.webhook_port, |address| address.port()),
            Arc::clone(&config.triggers.clock),
        )
        .with_codex(codex)
        .with_pi(pi)
        .with_computer_use(broker)
        .with_terminal_client(config.terminal_client)
        .with_login_path(config.login_path)
        .with_claude_search(config.claude_search)
        .with_install_setting(config.installs)
        .with_catalog_probes(config.catalog_probe)
        .with_turn_renewal(config.turn_renewal)
        .with_held_retry(config.held_retry)
        .with_chat_idle(config.chat_idle)
        .with_ensemblr(ensemblr, config.ensemblr_renewal)
        .with_process(Process::begun(config.socket.clone(), config.log));
        shared.updates = local_updates;
        let registry = Arc::new(Registry::new(shared).with_warm_spare(config.warm_spare));
        connectors::probe_after_start(&registry.shared);
        crate::model_probe::probe_after_start(&registry.shared, config.model_probe);
        registry.shared.accounts.resume();
        // What another Machine or a deletion changed while it was off reaches
        // the Skills directory before the first Task (ADR 0090).
        write_out_skills(Arc::clone(&registry.shared));
        let (shutdown, stopping) = watch::channel(false);
        // Before the sync engine, which waits for the trigger engine's first
        // read of the Automations (ADR 0092).
        let triggers = automation::spawn_engine(
            Arc::clone(&registry),
            config.triggers,
            webhook,
            stopping.clone(),
        );
        let sync = crate::sync::spawn_engine(Arc::clone(&registry));
        let ensemblr = crate::ensemblr::spawn(&registry, &stopping);
        // Finishes on the servers what moved to another Account (ADR 0097);
        // it stops with the sync engines.
        drop(crate::sync::spawn_moves(Arc::clone(&registry)));
        let computer_use = tokio::spawn(computer_use::listener::accept(
            computer_use_listener,
            Arc::clone(&registry),
            stopping.clone(),
        ));
        let updates = registry.shared.updates.worker.spawn(stopping.clone());
        let acceptor = tokio::spawn(accept(listener, Arc::clone(&registry), stopping));
        registry.shared.updates.worker.confirm_started();
        tracing::info!(socket = %config.socket.display(), "listening");
        Ok(Self {
            socket: config.socket,
            computer_use_socket,
            computer_use,
            registry,
            shutdown,
            acceptor,
            triggers,
            sync,
            ensemblr,
            updates,
            webhook: webhook_address,
            store: store_thread,
            locks: [socket_lock, computer_use_lock],
        })
    }

    /// The socket clients connect to.
    #[must_use]
    pub fn socket(&self) -> &Path {
        &self.socket
    }

    /// Where the webhook server listens, or `None` when it doesn't.
    #[must_use]
    pub const fn webhook_address(&self) -> Option<SocketAddr> {
        self.webhook
    }

    /// Completes when a client has asked the daemon to restart and the Tasks
    /// allow it: at once for a restart now, otherwise once none is working or
    /// waiting for an answer and no message or Run is coming in. From then
    /// on the daemon starts no turn and no Run. The caller then calls [`Daemon::shutdown`] and
    /// exits with [`crate::RESTART_EXIT_STATUS`].
    pub async fn restart_due(&self) {
        let shared = &self.registry.shared;
        shared
            .restart
            .due(&shared.admissions, || shared.busy_tasks())
            .await;
    }

    /// Waits for an installed update to be ready to relaunch.
    pub async fn update_restart_due(&self) -> ensemblr_update::daemon::Relaunch {
        self.registry.shared.updates.worker.restart_due().await
    }

    /// Stops serving clients and firing Triggers, stops every Task's
    /// `claude`, finishes writing history and removes the socket.
    pub async fn shutdown(self) {
        tracing::info!("shutting down");
        self.registry.shared.updates.worker.stop();
        self.registry.begin_stop();
        // Nobody receiving means the acceptor and the engine already ended.
        let _ended = self.shutdown.send(true);
        if let Some(updates) = self.updates
            && let Err(error) = updates.await
        {
            tracing::warn!(%error, "the update worker failed");
        }
        if let Err(error) = self.acceptor.await {
            tracing::warn!(%error, "the connection acceptor failed");
        }
        if let Err(error) = self.computer_use.await {
            tracing::warn!(%error, "the Computer use acceptor failed");
        }
        // Before the Tasks stop, so no Run starts after them.
        if let Err(error) = self.triggers.await {
            tracing::warn!(%error, "the trigger engine failed");
        }
        // A round or a job in flight holds the registry, which has to be
        // dropped before the store's thread can end.
        if let Err(error) = self.sync.await {
            tracing::warn!(%error, "the sync engine failed");
        }
        // It holds the registry too, and its poll hangs up as it stops.
        if let Some(ensemblr) = self.ensemblr
            && let Err(error) = ensemblr.await
        {
            tracing::warn!(%error, "following Ensemblr failed");
        }
        self.registry.stop().await;
        // A `claude auth login` would outlive the daemon, waiting for a
        // browser nobody watches.
        self.registry.cancel_sign_in().await;
        // The actors and connections held the last handles on the store, so
        // its thread finishes once they're gone.
        drop(self.registry);
        let store = self.store;
        match timeout(
            STORE_GRACE,
            tokio::task::spawn_blocking(move || store.join()),
        )
        .await
        {
            Ok(Ok(Ok(()))) => {}
            Ok(_) => tracing::error!("the history store's thread failed"),
            Err(_) => tracing::error!("the history store didn't finish in time"),
        }
        for socket in [&self.socket, &self.computer_use_socket] {
            match fs::remove_file(socket) {
                Ok(()) => {}
                Err(error) if error.kind() == ErrorKind::NotFound => {}
                Err(error) => {
                    tracing::warn!(%error, socket = %socket.display(), "couldn't remove a socket");
                }
            }
        }
        // Only now may another daemon take the sockets: its own are safe.
        drop(self.locks);
    }
}

/// Writes the Skills out in the background.
fn write_out_skills(shared: Arc<Shared>) {
    tokio::spawn(async move {
        // Logged there; the first Task's launch tries again.
        let _ = crate::skills::write_out(&shared).await;
    });
}

/// Removes the session directories of sandboxes a crashed daemon left in
/// `socket_directory`: the proxy socket, the settings and the directories.
/// Only a daemon holding the socket gets here, so none of them is in use.
/// What can't be removed is logged and left.
fn sweep_sandbox_sessions(socket_directory: &Path) {
    let directory = socket_directory.join("sandbox");
    let entries = match fs::read_dir(&directory) {
        Ok(entries) => entries,
        Err(error) if error.kind() == ErrorKind::NotFound => return,
        Err(error) => {
            tracing::warn!(%error, directory = %directory.display(), "couldn't look for stale sandbox sessions");
            return;
        }
    };
    for entry in entries.filter_map(Result::ok) {
        let path = entry.path();
        let removed = match entry.file_type() {
            Ok(kind) if kind.is_dir() => fs::remove_dir_all(&path),
            _ => fs::remove_file(&path),
        };
        match removed {
            Ok(()) => tracing::info!(path = %path.display(), "removed a stale sandbox session"),
            Err(error) => {
                tracing::warn!(%error, path = %path.display(), "couldn't remove a stale sandbox session");
            }
        }
    }
}

/// Accepts clients until shutdown, then waits for their connections to
/// close.
async fn accept(
    listening: socket::Listening,
    registry: Arc<Registry>,
    mut stopping: watch::Receiver<bool>,
) {
    let mut connections = JoinSet::new();
    let mut next = 0;
    loop {
        tokio::select! {
            accepted = listening.listener.accept() => match accepted {
                Ok((stream, _)) => {
                    if !socket::is_same_user(&stream) {
                        tracing::warn!("refused a connection from another user");
                        continue;
                    }
                    next += 1;
                    connections.spawn(connection::serve(
                        stream,
                        Arc::clone(&registry),
                        ConnectionId(next),
                        stopping.clone(),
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
    // The lock stays until the connections close.
    drop(listening.listener);
    while connections.join_next().await.is_some() {}
}

/// Opens the history store, after moving the one Account a daemon from
/// before several Accounts kept into `accounts.json` (ADR 0097).
fn open_store(layout: &Layout) -> Result<(StoreHandle, thread::JoinHandle<()>), StartError> {
    let database = layout.database();
    crate::account::migrate(layout, &database);
    StoreHandle::open(&database).map_err(|source| StartError::Store {
        path: database,
        source,
    })
}

/// The directory of the daemon's `socket`, where its other sockets and
/// leftovers go.
fn socket_directory(socket: &Path) -> PathBuf {
    socket
        .parent()
        .map_or_else(|| PathBuf::from("/"), ToOwned::to_owned)
}

#[cfg(test)]
mod tests {
    use std::os::unix::net::UnixListener;

    use super::*;

    #[test]
    fn stale_sandbox_sessions_are_removed_and_the_rest_stays() {
        let run = tempfile::tempdir().unwrap();
        let session = run.path().join("sandbox").join("0123abcd");
        fs::create_dir_all(session.join("nested")).unwrap();
        fs::write(session.join("settings.json"), "{}").unwrap();
        let _proxy = UnixListener::bind(session.join("proxy.sock")).unwrap();
        fs::write(run.path().join("sandbox").join("stray"), "x").unwrap();
        // The lock `socket::listen` holds.
        fs::write(run.path().join("daemon.sock.lock"), "").unwrap();

        sweep_sandbox_sessions(run.path());

        assert_eq!(fs::read_dir(run.path().join("sandbox")).unwrap().count(), 0);
        assert!(run.path().join("daemon.sock.lock").exists());
    }

    #[test]
    fn sweeping_without_a_sandbox_directory_does_nothing() {
        let run = tempfile::tempdir().unwrap();

        sweep_sandbox_sessions(run.path());

        let mut entries = fs::read_dir(run.path()).unwrap();
        let empty = entries.next().is_none();
        assert!(empty);
    }
}
