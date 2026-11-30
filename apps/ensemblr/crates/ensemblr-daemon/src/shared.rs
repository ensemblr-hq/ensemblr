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
use crate::socket::Lock;
use crate::state::State;
use crate::terminals::Terminals;

/// The daemon's state, shared by every connection and task.
#[derive(Debug)]
pub(crate) struct Shared {
    pub(crate) updates: Arc<Updates>,
    pub(crate) update_hints: tokio::sync::Mutex<crate::updates::Hints>,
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
    /// Serializes each cutover scan and the writes made from its exact
    /// fingerprint, so two clients cannot apply one reviewed plan twice.
    #[cfg(target_os = "linux")]
    pub(crate) cutover: tokio::sync::Mutex<()>,
}

impl Shared {
    /// Opens the shared state for a fixture and starts its lifecycle services.
    pub(crate) fn open(config: Config) -> Result<Arc<Self>, StartError> {
        let updates = Updates::new(
            ensemblr_update::App::Ensemblr,
            env!("CARGO_PKG_VERSION"),
            false,
        );
        let shared = Self::open_state(config, updates, None)?;
        ops::started(&shared);
        Ok(shared)
    }

    /// Reads the update switch, recovers or installs a deferred update, then
    /// opens the shared state for `config`. The caller holds the instance lock.
    ///
    /// # Errors
    ///
    /// Returns a relaunch request or a startup error from recovery or open.
    pub(crate) fn open_for_start(
        config: Config,
        stopping: &tokio::sync::watch::Receiver<bool>,
        locks: (Lock, Lock),
    ) -> Result<Arc<Self>, StartError> {
        let updates = Updates::new_for_instance(
            ensemblr_update::App::Ensemblr,
            env!("CARGO_PKG_VERSION"),
            false,
            &config.places.socket,
            [
                ("ENSEMBLR_ROOT", &config.places.root),
                ("ENSEMBLR_CONFIG_DIR", &config.places.config_dir),
                ("ENSEMBLR_DATA_DIR", &config.places.data_dir),
            ].into_iter().map(|(name, path)| (name.into(), path.as_os_str().to_owned())).collect(),
            (config.places.config_file(), crate::user_config::startup_updates_enabled),
        );
        updates.set_enabled(crate::user_config::startup_updates_enabled(
            &config.places.config_file(),
        ));
        if let Some(relaunch) = updates.prepare_start(|| !*stopping.borrow())? {
            return Err(StartError::UpdateRestart(Box::new(relaunch)));
        }
        Self::open_state(config, updates, Some(locks))
    }

    /// Opens the state for `config`, guarding migrations with `updates`.
    /// Returns the shared state with its watcher ready for lifecycle startup.
    ///
    /// # Errors
    ///
    /// Returns any store, Fleet or watcher initialization error.
    fn open_state(config: Config, updates: Arc<Updates>, locks: Option<(Lock, Lock)>) -> Result<Arc<Self>, StartError> {
        let state = State::open(&config, &updates, locks)?;
