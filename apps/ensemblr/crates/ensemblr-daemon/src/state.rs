//! What the lifecycle keeps: the store, the Projects and Workspaces folded
//! from it, a git-write lock per Project and an operation lock per
//! Workspace (phase 4, Builder C).
//!
//! The records sit behind a std `Mutex` held only for short, synchronous
//! sections; nothing awaits while holding it. Long operations take the
//! Workspace's lock, and git writes to one repository the Project's.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use ensemblr_core::config::UserConfig;
use ensemblr_core::layers::PersonalSettings;
use ensemblr_core::settings::Parsed;
use ensemblr_core::{EnvironmentId, Lifecycle, MoveId, Project, ProjectId, Workspace, WorkspaceId};
use ensemblr_protocol::{Failure, MoveFailure, SetupState, WorkState};
use tokio::sync::{Mutex as AsyncMutex, OnceCell, OwnedMutexGuard};
use tokio::task::AbortHandle;
use tokio::time::Instant;

use crate::config::Config;
use crate::settings;
use crate::shared::StartError;
use crate::socket::Lock;
use crate::store::{ArchiveRow, ProjectPlace, SetupMark, Store, WorkspacePlace};
use crate::user_config;

/// The lifecycle's state.
#[derive(Debug)]
pub(crate) struct State {
    store: Mutex<Store>,
    /// Field order closes the store before the data lock and then the socket lock.
    _data_lock: Option<Lock>,
    _socket_lock: Option<Lock>,
    records: Mutex<Records>,
    project_locks: Mutex<HashMap<ProjectId, Arc<AsyncMutex<()>>>>,
    workspace_locks: Mutex<HashMap<WorkspaceId, Arc<AsyncMutex<()>>>>,
    user_config: Mutex<UserConfig>,
    /// `gh`'s login, asked once per run.
    pub(crate) gh_login: OnceCell<Option<String>>,
    /// The setup scripts running, by Workspace: their process group.
    setups: Mutex<HashMap<WorkspaceId, Running>>,
    /// The Workspaces held for a Move, by Workspace (ADR 0194).
    holds: Mutex<HashMap<WorkspaceId, Held>>,
    /// The Workspaces another Machine of the Fleet asked for, noted as the
    /// request came in, so every summary of them says so. Kept for the
    /// run: it is only read to tell a client of a new Workspace.
    asked_afar: Mutex<HashSet<WorkspaceId>>,
    /// Tasks to stop with the daemon.
    tasks: Mutex<Vec<AbortHandle>>,
}

/// A Workspace held for a Move: from Prepare until Finish, Abandon or the
/// hold's expiry. Its Move's package is at `package`.
#[derive(Debug, Clone)]
pub(crate) struct Held {
    /// The Move.
    pub(crate) mv: MoveId,
    /// The Environment it goes to.
    pub(crate) to: EnvironmentId,
    /// What the Workspace was doing when the hold began: what Abandon puts
    /// back.
    pub(crate) before: WorkState,
    /// The package, once it is written.
    pub(crate) package: Option<PathBuf>,
    /// When a `Read`, `Status` or `Finish` last came for the Move.
    pub(crate) touched: Instant,
}

/// A setup script that is running.
#[derive(Debug)]
pub(crate) struct Running {
    /// The process group it leads, once it started.
    pub(crate) leader: Option<u32>,
    /// The task waiting for it.
    pub(crate) task: AbortHandle,
}

/// Every Project and Workspace this Machine has.
#[derive(Debug, Default)]
pub(crate) struct Records {
    /// By id.
    pub(crate) projects: BTreeMap<ProjectId, ProjectEntry>,
    /// By id.
    pub(crate) workspaces: BTreeMap<WorkspaceId, WorkspaceEntry>,
}

/// A Project and what this Machine keeps about it.
#[derive(Debug, Clone)]
pub(crate) struct ProjectEntry {
    /// The record.
    pub(crate) project: Project,
    /// Its checkout.
    pub(crate) place: ProjectPlace,
    /// The user's overrides.
    pub(crate) personal: PersonalSettings,
}

/// A Workspace and what this Machine keeps about it.
#[derive(Debug, Clone)]
pub(crate) struct WorkspaceEntry {
    /// The record.
    pub(crate) workspace: Workspace,
    /// Its worktree and port.
    pub(crate) place: WorkspacePlace,
    /// What is happening to it.
    pub(crate) work: WorkState,
    /// Its setup script.
    pub(crate) setup: SetupState,
    /// Its worktree's `settings.toml`.
    pub(crate) settings: Parsed,
    /// Its last successful setup.
    pub(crate) mark: Option<SetupMark>,
    /// Where its archive is.
    pub(crate) archive: Option<ArchiveRow>,
}

/// `mutex`'s guard, whether or not a panic poisoned it: every section
/// leaves the records whole.
pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl State {
    /// Opens the store under `config`'s data directory and folds it, and
    /// reads `config.json`. Confirms the candidate through `updates` before
    /// any pending migration.
    ///
    /// # Errors
    ///
    /// Returns an error if the store, config directory or migration
    /// confirmation fails.
    pub(crate) fn open(
        config: &Config,
        updates: &ensemblr_update::daemon::Updates,
        locks: Option<(Lock, Lock)>,
    ) -> Result<Self, StartError> {
