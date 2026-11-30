//! What every part of the daemon reaches through one `Arc<Shared>`: its
//! config, the lifecycle's state, what clients see change, the running
//! Sessions and the counters.

use std::error::Error;
use std::io;
use std::path::PathBuf;
use std::sync::Arc;

use crate::config::Config;
use crate::files::index::Indexes;
use crate::live::Live;
use crate::metrics::Metrics;
use crate::ops;
use crate::review::Review;
use crate::sessions::Sessions;
use crate::settings_ops::Services;
use crate::socket::Lock;
use crate::state::State;
use crate::terminals::Terminals;

/// The daemon's state, shared by every connection and task.
#[derive(Debug)]
pub(crate) struct Shared {
    /// What it runs with.
    pub(crate) config: Config,
    /// Projects and Workspaces, the store and the locks.
    pub(crate) state: State,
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
    /// Serializes each apply rescan and the writes made from its exact
    /// fingerprint, so two clients cannot apply one reviewed plan twice.
    pub(crate) cutover: tokio::sync::Mutex<()>,
    /// The one desktop connection that has claimed the cutover review.
    pub(crate) cutover_claim: std::sync::Mutex<crate::cutover::Claim>,
}

impl Shared {
    /// Opens fixture state for `config` without a daemon's socket and data locks.
    pub(crate) fn open(config: Config) -> Result<Arc<Self>, StartError> {
        Self::open_with_locks(config, None)
    }

    /// Opens `config`'s store with its optional data and socket locks, then
    /// starts the watcher and lifecycle. Call it inside a tokio runtime.
    pub(crate) fn open_with_locks(
        config: Config,
        locks: Option<(Lock, Lock)>,
    ) -> Result<Arc<Self>, StartError> {
        let state = State::open(&config, locks)?;
        let fleet = crate::fleet::Fleet::load(&state).map_err(|error| StartError::Store {
            path: config.places.database(),
            source: Box::new(error),
        })?;
        let live = Live::start(&config)?;
        let sessions = Sessions::new(&config);
        let terminals = Terminals::new(&config);
        let review = Review::new(&config);
        let settings = Services::new(&config);
        let integrations = crate::integrations::Integrations::new(&config);
        let dictation = Arc::new(crate::dictation::Dictations::new(&config.places.data_dir));
        let shared = Arc::new(Self {
            config,
            state,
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
            cutover: tokio::sync::Mutex::new(()),
            cutover_claim: std::sync::Mutex::default(),
        });
        ops::started(&shared);
        Ok(shared)
    }

    /// Stops the in-process fixture's work and watcher while the caller keeps its state.
    pub(crate) fn close(self: &Arc<Self>) {
        Arc::clone(self).close_owned();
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
