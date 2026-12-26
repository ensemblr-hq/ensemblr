//! What every part of the daemon reaches through one `Arc<Shared>`: its
//! config, the lifecycle's state, what clients see change, the running
//! Sessions and the counters.

use std::error::Error;
use std::io;
use std::path::PathBuf;
use std::sync::Arc;

use ensemblr_update::daemon::Updates;

use crate::config::Config;
use crate::files::index::Indexes;
use crate::live::Live;
use crate::metrics::Metrics;
use crate::ops;
use crate::review::Review;
use crate::sessions::Sessions;
use crate::settings_ops::Services;
use crate::state::State;
use crate::terminals::Terminals;
use ensemblr_socket::local::{DataLock, Listening, SocketError, SocketLock};
use ensemblr_socket::tasks::Tasks;

/// The daemon's state, shared by every connection and task.
#[derive(Debug)]
pub(crate) struct Shared {
    /// The tasks no handle is kept of, dropped if one outlasts the others at
    /// shutdown.
    pub(crate) tasks: Tasks,
    pub(crate) updates: Arc<Updates>,
    pub(crate) update_hints: tokio::sync::Mutex<crate::updates::Hints>,
    /// What it runs with.
    pub(crate) config: Config,
    /// Projects and Workspaces, the store and the locks.
    pub(crate) state: Arc<State>,
    /// Destinations reserved by in-flight Project clones or adoptions.
    pub(crate) clone_claims: crate::projects::CloneClaims,
    /// Subscribers, the watcher and change stats.
    pub(crate) live: Live,
    /// The Sessions with a Harness running.
    pub(crate) sessions: Sessions,
    /// Every terminal (phase 9).
    pub(crate) terminals: Terminals,
    /// Each open Workspace's file index (phase 8).
    pub(crate) files: Indexes,
    /// What the daemon has done, for `Request::Metrics`.
    pub(crate) metrics: Metrics,
    /// Review, diff and pull requests (phase 10).
    pub(crate) review: Review,
    /// Phase 15's services: the config, the setup checks, the palette,
    /// Open in.
    pub(crate) settings: Services,
    /// Phase 11's parts' state: the gate's snapshot, plans, the compute
    /// queue, the inhibitor, linked directories, restores' notes.
    pub(crate) agent: crate::agent::Agent,
    /// The control layer's state (phase 12): the server and its tokens,
    /// the policy's ledger and confirmations, the conversations' waits.
    pub(crate) control: crate::control::Control,
    /// Phase 14's parts' state: the keyring, Linear, Infisical, the
    /// Secret rows and the Backlog.
    pub(crate) integrations: crate::integrations::Integrations,
    /// The pictures being fetched for answers (ADR 0132).
    pub(crate) media: crate::media::Fetches,
    /// The speech model, its download and transcription (ADR 0142).
    pub(crate) dictation: Arc<crate::dictation::Dictations>,
    /// This Machine's key, its Fleet's list and where it listens (ADR 0192).
    pub(crate) fleet: crate::fleet::Fleet,
    /// Project automations: the engine's clock, gates and cached
    /// declarations (ADR 0250).
    pub(crate) automations: crate::automation::Automations,
    /// Serializes each apply rescan and the writes made from its exact
    /// fingerprint, so two clients cannot apply one reviewed plan twice.
    pub(crate) cutover: tokio::sync::Mutex<()>,
    /// The one desktop connection that has claimed the cutover review.
    pub(crate) cutover_claim: std::sync::Mutex<crate::cutover::Claim>,
    /// A test's pause inside a Workspace creation, after its worktree is
    /// made and before it is recorded.
    #[cfg(test)]
    pub(crate) creation_pause: std::sync::Mutex<Option<crate::workspaces::pause::Pause>>,
}

impl Shared {
    /// Opens the shared state for a fixture and starts its lifecycle services.
    pub(crate) fn open(config: Config) -> Result<Arc<Self>, StartError> {
        let updates = Updates::new(
            ensemblr_update::App::Ensemblr,
            env!("CARGO_PKG_VERSION"),
            false,
        );
        let state = State::open(&config, None)?;
        let fleet = Self::load_fleet(&config, &state)?;
        let live = Live::start(&config)?;
        let shared = Self::assemble(config, updates, state, fleet, live);
        ops::started(&shared);
        Ok(shared)
    }

    /// Recovers updates for `config` under both instance `locks`, opens the store
    /// and confirms on a listening socket before the prepared watcher routes events.
    /// Uses `stopping` to cancel recovery and returns shared state with its owned listener.
    ///
    /// # Errors
    ///
    /// Returns a relaunch request or a startup error from recovery or open.
    pub(crate) fn open_for_start(
        config: Config,
        stopping: &tokio::sync::watch::Receiver<bool>,
        locks: (DataLock, SocketLock),
    ) -> Result<(Arc<Self>, Listening), StartError> {
        let updates = Updates::new_for_instance(
            ensemblr_update::App::Ensemblr,
            env!("CARGO_PKG_VERSION"),
            false,
            &config.places.data_dir,
            &config.places.socket,
            (
                config.places.config_file(),
                crate::user_config::startup_updates_enabled,
            ),
        );
        updates.set_enabled(crate::user_config::startup_updates_enabled(
            &config.places.config_file(),
        ));
        if let Some(relaunch) = updates.prepare_start(|| !*stopping.borrow())? {
            return Err(StartError::UpdateRestart(Box::new(relaunch)));
        }
        let socket = locks.1.clone();
        let state = State::open(&config, Some(locks))?;
        let (fleet, live, listener) = Self::listen_and_confirm(&config, &state, socket, || {
            updates.confirm_started(*stopping.borrow());
        })?;
        Ok((
            Self::assemble(config, updates, state, fleet, live),
            listener,
        ))
    }

    /// Reads the Fleet from `state`, prepares the watcher and listens on `config`'s
    /// socket under the supplied `socket` claim before calling `confirm`.
    /// Returns Fleet state, the watcher and listener, routing events once confirmed.
    ///
    /// # Errors
    ///
    /// Returns a Fleet, watcher or listener error without confirming.
    pub(crate) fn listen_and_confirm(
        config: &Config,
        state: &State,
        socket: SocketLock,
        confirm: impl FnOnce(),
    ) -> Result<(crate::fleet::Fleet, Live, Listening), StartError> {
        let fleet = Self::load_fleet(config, state)?;
        let (live, start) = Live::prepare(config)?;
        let listener = socket.bind()?;
        confirm();
        let _started = start.send(());
        Ok((fleet, live, listener))
    }

    /// Loads the Fleet from `state` and uses `config` to report a store error.
    ///
    /// # Errors
    ///
    /// Returns an error if the Fleet's saved records cannot be read.
    fn load_fleet(config: &Config, state: &State) -> Result<crate::fleet::Fleet, StartError> {
        crate::fleet::Fleet::load(state).map_err(|error| StartError::Store {
            path: config.places.database(),
            source: Box::new(error),
        })
    }

    /// Builds the daemon's shared state and services from `config`, the open
    /// store `state`, the loaded `fleet`, the update worker `updates`, and the
    /// live watcher `live`. Returns the shared state in an `Arc`.
    fn assemble(
        config: Config,
        updates: Arc<Updates>,
        state: State,
        fleet: crate::fleet::Fleet,
        live: Live,
    ) -> Arc<Self> {
        let sessions = Sessions::new(&config);
        let terminals = Terminals::new(&config);
        let review = Review::new(&config);
        let settings = Services::new(&config);
        let integrations = crate::integrations::Integrations::new(&config);
        let dictation = Arc::new(crate::dictation::Dictations::new(&config.places.data_dir));
        Arc::new(Self {
            tasks: Tasks::default(),
            update_hints: tokio::sync::Mutex::default(),
            updates,
            config,
            state: Arc::new(state),
            live,
            sessions,
            terminals,
            files: Indexes::default(),
            metrics: Metrics::default(),
            review,
            settings,
            agent: crate::agent::Agent::default(),
            control: crate::control::Control::default(),
            integrations,
            media: crate::media::Fetches::default(),
            dictation,
            fleet,
            automations: crate::automation::Automations::default(),
            cutover: tokio::sync::Mutex::new(()),
            clone_claims: crate::projects::CloneClaims::default(),
            cutover_claim: std::sync::Mutex::default(),
            #[cfg(test)]
            creation_pause: std::sync::Mutex::default(),
        })
    }

    /// Stops the in-process fixture's work and watcher while the caller keeps
    /// its state, and writes the timeline entries still waiting.
    pub(crate) fn close(self: &Arc<Self>) {
        Arc::clone(self).close_owned();
        crate::sessions::flush_timeline(self);
    }

    /// Stops the daemon's store users, then gives up this task's store reference
    /// before stopping the watcher, which can block on the OS.
    pub(crate) fn close_owned(self: Arc<Self>) {
        ops::stopping(&self);
        let live = self.live.clone();
        drop(self);
        live.stop();
    }
}

/// Why the daemon couldn't start.
#[derive(Debug, thiserror::Error)]
pub enum StartError {
    /// The update's startup recovery or confirmation failed.
    #[error("couldn't settle the application update before serving clients")]
    UpdateStartup(#[from] ensemblr_update::UpdateError),
    /// An update requires relaunch before serving clients.
    #[error("the daemon is restarting after an application update")]
    UpdateRestart(Box<ensemblr_update::daemon::Relaunch>),
    /// An installed app owns one of the daemon's places (ADR 0218).
    #[error("protected place: {}", path.display())]
    Forbidden {
        /// The place.
        path: PathBuf,
    },
    /// Another daemon answers on the socket.
    #[error("another daemon is running on {}", socket.display())]
    InUse {
        /// The socket.
        socket: PathBuf,
    },
    /// Another daemon holds the data directory.
    #[error("another daemon is using {}", path.display())]
    DataInUse {
        /// The data directory.
        path: PathBuf,
    },
    /// Something that isn't a socket is where the socket goes.
    #[error("something that isn't a socket is at {}", socket.display())]
    Occupied {
        /// The socket's path.
        socket: PathBuf,
    },
    /// Listening on the socket failed.
    #[error("couldn't listen on {}", socket.display())]
    Listen {
        /// The socket.
        socket: PathBuf,
        /// Why.
        #[source]
        source: io::Error,
    },
    /// A directory the daemon needs couldn't be made ready.
    #[error("couldn't prepare {}", path.display())]
    Directory {
        /// The directory.
        path: PathBuf,
        /// Why.
        #[source]
        source: io::Error,
    },
    /// The store couldn't be opened.
    #[error("couldn't open the store at {}", path.display())]
    Store {
        /// The database.
        path: PathBuf,
        /// Why.
        #[source]
        source: Box<dyn Error + Send + Sync>,
    },
    /// The file watcher couldn't start.
    #[error("couldn't start the file watcher")]
    Watch(#[source] Box<dyn Error + Send + Sync>),
}

impl From<SocketError> for StartError {
    /// Maps shared socket `error` to the daemon's startup error.
    fn from(error: SocketError) -> Self {
        match error {
            SocketError::InUse(socket) => Self::InUse { socket },
            SocketError::DataInUse(path) => Self::DataInUse { path },
            SocketError::Occupied(socket) => Self::Occupied { socket },
            SocketError::Bind {
                path: socket,
                source,
            } => Self::Listen { socket, source },
            SocketError::Directory { path, source } | SocketError::DataLock { path, source } => {
                Self::Directory { path, source }
            }
            SocketError::NoDirectory(path) => Self::Directory {
                path,
                source: io::ErrorKind::InvalidInput.into(),
            },
            SocketError::Untrusted(path) => Self::Directory {
                path,
                source: io::ErrorKind::PermissionDenied.into(),
            },
        }
    }
}
