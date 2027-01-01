//! Starting and stopping the daemon.

use std::fs;
use std::io::{self, ErrorKind};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use concierge_store::{Store, StoreError};
use ensemblr_claude::{Cli, CliBackend};
use ensemblr_codex::{Codex, CodexBackend};
use ensemblr_muse::{Muse, MuseBackend};
use ensemblr_pi::{Pi, PiBackend};
use tokio::sync::watch;
use tokio::task::JoinHandle;
use tokio::time::timeout;

use crate::agents;
use crate::automation::{self, WebhookListener};
use crate::computer_use::{self, Broker};
use crate::config::Config;
use crate::connection::{self, ConnectionId};
use crate::connectors;
use crate::diagnostics::Process;
use crate::layout::Layout;
use crate::leftovers;
use crate::registry::{Registry, Shared};
use crate::store::StoreHandle;
use crate::task::Sandboxing;
use ensemblr_socket::local::{DataLock, Listening, SocketError, SocketLock};

/// How long the store's thread gets to finish its last writes on shutdown.
const STORE_GRACE: Duration = Duration::from_secs(10);

/// How long the store's thread gets to close once the tasks still holding the
/// store are dropped.
const STORE_CLOSE_GRACE: Duration = Duration::from_secs(1);

/// Why the daemon couldn't start.
#[derive(Debug, thiserror::Error)]
pub enum StartError {
    /// The update's startup recovery or confirmation failed.
    #[error("couldn't settle the application update before serving clients")]
    UpdateStartup(#[from] ensemblr_update::UpdateError),
    /// An update requires relaunch before serving clients.
    #[error("the daemon is restarting after an application update")]
    UpdateRestart(Box<ensemblr_update::daemon::Relaunch>),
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
    /// Serves the Computer use socket.
    computer_use: JoinHandle<()>,
    /// Serves the tools Tasks' agents start other agents with, when it found
    /// a port to listen on.
    agents: Option<JoinHandle<()>>,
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
    locks: [SocketLock; 2],
}

impl Daemon {
    /// Opens the history store, makes the socket's directory private, and
    /// starts serving clients on `config.socket`. Call it inside a tokio
    /// runtime: the daemon's work runs on it.
    /// Takes the instance lock before update recovery and confirms the
    /// candidate before serving clients or starting Tasks. Data paths are
    /// canonicalized for the Harness and Scratch scan.
    /// The Trigger engine starts before Sync, which waits for its initial
    /// Automation read (ADR 0092).
    ///
    /// # Errors
    ///
    /// [`StartError::Data`] when the data directory isn't there,
    /// [`StartError::Store`] when the database can't be opened, and
    /// [`StartError::Socket`] when the socket can't be set up, for example
    /// because another daemon already runs on it. An update that needs a
    /// relaunch or can't safely proceed also stops startup.
    pub fn start(config: Config) -> Result<Self, StartError> {
        Self::start_with_shutdown(config, &watch::channel(false).1)
    }

    /// Starts the daemon on `config`, allowing `stopping` to cancel a deferred swap.
    ///
    /// # Errors
    ///
    /// Returns the same startup errors as [`Self::start`].
    pub fn start_with_shutdown(
        config: Config,
        stopping: &watch::Receiver<bool>,
    ) -> Result<Self, StartError> {
        let ensemblr = config.ensemblr_places();
        let Startup {
            layout,
            local_updates,
            listener,
            socket_lock,
            store,
            store_thread,
            computer_use_socket,
            computer_use_listener,
            computer_use_lock,
        } = Startup::open(&config, stopping)?;
        let socket_directory = socket_directory(&config.socket);
        let ledger = process_ledger(&socket_directory);
        let broker = Arc::new(Broker::new(
            config.computer_use,
            computer_use_socket.clone(),
        ));
        let sandboxing = Sandboxing {
            sandbox: config.sandbox,
            settings: config.sandbox_settings,
            socket_directory,
        };
        let webhook = webhook_listener(config.triggers.webhook, config.webhook_port);
        let webhook_address = webhook.address();
        let (codex, pi, muse) =
            other_backends((config.codex, config.pi, config.muse), &layout, &ledger);
        let mut shared = Shared::new(
            store,
            config
                .cli
                .map(|cli| CliBackend::new(cli).with_ledger(ledger)),
            layout,
            config.notifier,
            sandboxing,
            webhook_address.map_or(config.webhook_port, |address| address.port()),
            Arc::clone(&config.triggers.clock),
        )
        .with_codex(codex)
        .with_muse(muse)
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
        .with_tool_gate_hold(config.tool_gate_hold)
        .with_ensemblr(ensemblr, config.ensemblr_renewal)
        .with_ensemblr_memory_wait(config.ensemblr_memory_wait)
        .with_process(Process::begun(config.socket.clone(), config.log));
        shared.updates = local_updates;
        shared.updates.worker.confirm_started(*stopping.borrow());
        sweep_agent_states(&shared.layout);
        let agents_listener = shared.agents.listen();
        let registry = Arc::new(Registry::new(shared).with_warm_spare(config.warm_spare));
        connectors::probe_after_start(&registry.shared);
        registry.shared.accounts.resume();
        write_out_skills(Arc::clone(&registry.shared));
        let (shutdown, stopping) = watch::channel(false);
        let relist_every = config.model_probe.then_some(config.relist_every);
        crate::model_probe::probe_after_start(&registry.shared, relist_every, &stopping);
        let agents = agents::spawn(&registry.shared.agents, agents_listener, stopping.clone());
        let triggers = automation::spawn_engine(
            Arc::clone(&registry),
            config.triggers,
            webhook,
            stopping.clone(),
        );
        let sync = crate::sync::spawn_engine(Arc::clone(&registry));
        let ensemblr = crate::ensemblr::spawn(&registry, &stopping);
        drop(crate::sync::spawn_moves(Arc::clone(&registry)));
        let computer_use = tokio::spawn(computer_use::listener::accept(
            computer_use_listener,
            Arc::clone(&registry),
            stopping.clone(),
        ));
        let updates = crate::updates::spawn(Arc::clone(&registry), stopping.clone());
        let acceptor = tokio::spawn(accept(listener, Arc::clone(&registry), stopping));
        tracing::info!(socket = %config.socket.display(), "listening");
        Ok(Self {
            computer_use,
            agents,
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
            .due(&shared.updates.worker, || shared.busy_tasks())
            .await;
    }

    /// Waits for an installed update to be ready to relaunch.
    pub async fn update_restart_due(&self) {
        self.registry.shared.updates.worker.restart_due().await;
    }

    /// Cancels pending updates and returns a committed handoff to perform after shutdown.
    pub async fn finish_update_on_shutdown(&self) -> Option<ensemblr_update::daemon::Relaunch> {
        self.registry
            .shared
            .updates
            .worker
            .stop_and_relaunch()
            .await
    }

    /// Stops serving clients and firing Triggers, stops every Task's
    /// `claude`, finishes writing history and removes the socket.
    ///
    /// The order matters. The trigger engine ends before the Tasks stop, so
    /// no new Run starts after them. The sync engine and the Ensemblr
    /// follower hold the registry, which has to be dropped before the
    /// store's thread can end. A browser sign-in still waiting is cancelled,
    /// since it would outlive the daemon. A task that still holds the store
    /// after [`STORE_GRACE`] is dropped (ADR 0273).
    pub async fn shutdown(self) {
        tracing::info!("shutting down");
        self.registry.begin_stop();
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
        if let Some(agents) = self.agents
            && let Err(error) = agents.await
        {
            tracing::warn!(%error, "serving the agents' tools failed");
        }
        if let Err(error) = self.triggers.await {
            tracing::warn!(%error, "the trigger engine failed");
        }
        if let Err(error) = self.sync.await {
            tracing::warn!(%error, "the sync engine failed");
        }
        if let Some(ensemblr) = self.ensemblr
            && let Err(error) = ensemblr.await
        {
            tracing::warn!(%error, "following Ensemblr failed");
        }
        self.registry.stop().await;
        self.registry.cancel_sign_in().await;
        let tasks = self.registry.shared.tasks.clone();
        drop(self.registry);
        let store = self.store;
        let mut closing = tokio::task::spawn_blocking(move || store.join());
        let mut closed = timeout(STORE_GRACE, &mut closing).await;
        if closed.is_err() {
            tracing::warn!("a task still holds the history store; dropping it");
            tasks.end();
            closed = timeout(STORE_CLOSE_GRACE, closing).await;
        }
        match closed {
            Ok(Ok(Ok(()))) => {}
            Ok(_) => tracing::error!("the history store's thread failed"),
            Err(_) => tracing::error!("the history store didn't finish in time"),
        }
        drop(self.locks);
    }
}

/// Removes the state folders of the agents the last daemon ran (ADR 0326):
/// an agent is known only while its daemon runs, so nothing opens one again.
/// What can't be removed from `layout` is logged and left.
fn sweep_agent_states(layout: &Layout) {
    let states = layout.agent_states();
    match fs::remove_dir_all(&states) {
        Ok(()) => tracing::info!("removed the last daemon's agents' state folders"),
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        Err(error) => {
            tracing::warn!(%error, folder = %states.display(), "couldn't remove the last daemon's agents' state folders");
        }
    }
}

/// Writes the Skills out in the background.
fn write_out_skills(shared: Arc<Shared>) {
    shared.tasks.clone().spawn(async move {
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

/// Accepts clients on `listening` and serves them from `registry` until
/// `stopping` says shutdown, then waits for their connections to close.
async fn accept(listening: Listening, registry: Arc<Registry>, stopping: watch::Receiver<bool>) {
    let serving = stopping.clone();
    let mut next = 0;
    listening
        .accept_until(stopping, "connection", move |stream, pid| {
            next += 1;
            connection::serve(
                stream,
                Arc::clone(&registry),
                ConnectionId(next),
                serving.clone(),
                pid,
            )
        })
        .await;
}

/// The backends of the Harnesses besides Claude Code that the daemon found,
/// each reporting its processes to `ledger`.
fn other_backends(
    found: (Option<Codex>, Option<Pi>, Option<Muse>),
    layout: &Layout,
    ledger: &Arc<leftovers::Ledger>,
) -> (Option<CodexBackend>, Option<PiBackend>, Option<MuseBackend>) {
    let (codex, pi, muse) = found;
    let codex = codex.map(|codex| CodexBackend::new(codex).with_ledger(Arc::clone(ledger) as _));
    let pi = pi.map(|pi| {
        let pi_home = pi.home_directory(layout.home());
        PiBackend::new(pi, layout.pi_extension(), pi_home).with_ledger(Arc::clone(ledger) as _)
    });
    let muse = muse.map(|muse| {
        MuseBackend::new(muse, layout.muse_states().join("shared"))
            .with_ledger(Arc::clone(ledger) as _)
    });
    (codex, pi, muse)
}

/// Reaps leftover processes under `directory` and returns the new process ledger.
fn process_ledger(directory: &Path) -> Arc<leftovers::Ledger> {
    leftovers::sweep(directory);
    sweep_sandbox_sessions(directory);
    Arc::new(leftovers::Ledger::new(directory))
}

/// The confirmed instance, history store and Computer use socket before starting services.
#[derive(Debug)]
struct Startup {
    layout: Layout,
    local_updates: crate::updates::LocalUpdates,
    listener: Listening,
    socket_lock: SocketLock,
    store: StoreHandle,
    store_thread: thread::JoinHandle<()>,
    computer_use_socket: PathBuf,
    computer_use_listener: Listening,
    computer_use_lock: SocketLock,
}

impl Startup {
    /// Opens `config` under socket and history claims, recovering updates while `stopping` permits.
    /// Returns the confirmed instance before services admit work.
    /// # Errors
    /// Returns data, lock, update, listener or store startup errors.
    fn open(config: &Config, stopping: &watch::Receiver<bool>) -> Result<Self, StartError> {
        let data = fs::canonicalize(&config.data).map_err(|source| StartError::Data {
            path: config.data.clone(),
            source,
        })?;
        let layout = Layout::new(data, config.home.clone())
            .with_claude_config(config.cli.as_ref().and_then(Cli::config_directory))
            .with_trash(config.trash.clone());
        let startup_lock = SocketLock::take(&config.socket)?;
        let data_lock = DataLock::take(layout.data())?;
        let local_updates = crate::updates::LocalUpdates::load_for_socket(
            config
                .sandbox_settings
                .as_deref()
                .and_then(Path::parent)
                .unwrap_or_else(|| layout.data()),
            layout.data(),
            &config.socket,
        );
        if let Some(relaunch) = local_updates.worker.prepare_start(|| !*stopping.borrow())? {
            return Err(StartError::UpdateRestart(Box::new(relaunch)));
        }
        let listener = startup_lock.clone().bind()?;
        let socket_lock = startup_lock;
        let (store, store_thread) = open_store(&layout, data_lock)?;
        let socket_directory = socket_directory(&config.socket);
        let computer_use_socket = socket_directory.join(computer_use::listener::SOCKET_NAME);
        let computer_use_lock = SocketLock::take(&computer_use_socket)?;
        let computer_use_listener = computer_use_lock.clone().bind()?;
        Ok(Self {
            layout,
            local_updates,
            listener,
            socket_lock,
            store,
            store_thread,
            computer_use_socket,
            computer_use_listener,
            computer_use_lock,
        })
    }
}

/// Opens and migrates the history store for `layout`. Returns its handle
/// and writer thread, which holds `data_lock` until the store closes.
///
/// # Errors
///
/// Returns a history store error.
fn open_store(
    layout: &Layout,
    data_lock: DataLock,
) -> Result<(StoreHandle, thread::JoinHandle<()>), StartError> {
    let database = layout.database();
    let store_error = |source| StartError::Store {
        path: database.clone(),
        source,
    };
    let store = Store::open(&database).map_err(store_error)?;
    StoreHandle::from_store(store, Some(data_lock)).map_err(store_error)
}

/// The webhook server's listener on `port`, or none unless it is `on`.
fn webhook_listener(on: bool, port: u16) -> WebhookListener {
    if on {
        WebhookListener::bind(port)
    } else {
        WebhookListener::Off
    }
}

/// The directory of the daemon's `socket`, where its other sockets and
/// leftovers go.
fn socket_directory(socket: &Path) -> PathBuf {
    socket
        .parent()
        .map_or_else(|| PathBuf::from("/"), ToOwned::to_owned)
}

#[cfg(test)]
mod folder_tests;

#[cfg(test)]
mod tests {
    use std::os::unix::net::UnixListener;

    use super::*;

    #[test]
    fn self_check_reports_the_fresh_store_schema_projection_and_event_format() {
        let scratch = tempfile::tempdir().unwrap();
        let database = scratch.path().join("concierge.db");
        drop(Store::open(&database).unwrap());
        let db = rusqlite::Connection::open(&database).unwrap();
        let schema: u32 = db
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap();
        let fold: String = db
            .query_row(
                "SELECT value FROM meta WHERE key = 'projections'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        let report =
            ensemblr_update::daemon::self_check_json("0.3.0", crate::STORE_FORMATS).unwrap();
        let report: serde_json::Value = serde_json::from_slice(&report).unwrap();
        assert_eq!(
            report["store_formats"],
            serde_json::json!({
                "history_schema": schema,
                "history_projection": fold.parse::<u32>().unwrap(),
                "events": crate::EVENT_FORMAT,
            }),
        );
    }

    #[tokio::test]
    async fn a_second_socket_cannot_open_the_same_history_store() {
        let scratch = tempfile::tempdir().unwrap();
        let data = scratch.path().join("data");
        fs::create_dir(&data).unwrap();
        let config = |name: &str| {
            Config::new(
                scratch.path().join(name).join("daemon.sock"),
                data.clone(),
                scratch.path().to_owned(),
                None,
            )
        };
        let stopping = watch::channel(false).1;
        let first = Startup::open(&config("first"), &stopping).unwrap();
        let second = config("second");
        assert!(matches!(
            Startup::open(&second, &stopping),
            Err(StartError::Socket(SocketError::DataInUse(path))) if path == data.canonicalize().unwrap()
        ));
        assert!(!second.socket.exists());

        let Startup {
            store,
            store_thread,
            ..
        } = first;
        drop(store);
        store_thread.join().unwrap();
        let Startup {
            store,
            store_thread,
            ..
        } = Startup::open(&second, &stopping).unwrap();
        drop(store);
        store_thread.join().unwrap();
    }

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
