//! What the lifecycle keeps: the store, the Projects and Workspaces folded
//! from it, a git-write lock per Project and an operation lock per
//! Workspace (phase 4, Builder C).
//!
//! The records sit behind a std `Mutex` held only for short, synchronous
//! sections; nothing awaits while holding it. Long operations take the
//! Workspace's lock, and git writes to one repository the Project's.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::ops::Deref;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use ensemblr_core::config::UserConfig;
use ensemblr_core::layers::PersonalSettings;
use ensemblr_core::settings::Parsed;
use ensemblr_core::{
    EnvironmentId, Lifecycle, MoveId, Project, ProjectId, SessionId, SessionRecord, Workspace,
    WorkspaceId,
};
use ensemblr_protocol::{Failure, MoveFailure, SetupState, WorkState};
use tokio::sync::{Mutex as AsyncMutex, OnceCell, OwnedMutexGuard};
use tokio::task::AbortHandle;
use tokio::time::Instant;

use crate::config::Config;
use crate::settings;
use crate::shared::StartError;
use crate::store::{ArchiveRow, ProjectPlace, SetupMark, Store, WorkspacePlace};
use crate::user_config;
use ensemblr_socket::local::{DataLock, SocketLock};

/// The lifecycle's state.
#[derive(Debug)]
pub(crate) struct State {
    store: Mutex<Store>,
    /// Field order closes the store before the data lock and then the socket lock.
    _data_lock: Option<DataLock>,
    _socket_lock: Option<SocketLock>,
    records: Mutex<Records>,
    /// Held from a record's commit until everyone heard of it
    /// ([`State::recording`]).
    recording: Mutex<()>,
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
    /// The Workspaces whose start was interrupted, as `automation_interrupted`
    /// holds them: read at start and noted where a report is written, so a
    /// summary reads no store. Nothing else is locked while this one is, so it
    /// may be taken under any. One deleted since stays, and names nothing.
    interrupted: Mutex<HashSet<WorkspaceId>>,
    /// Tasks to stop with the daemon.
    tasks: Mutex<Vec<AbortHandle>>,
}

/// A Workspace held for a Move: from Prepare until Finish, Abandon or the
/// hold's expiry. Its Move's package is at `package`. An automatic archive
/// holds one the same way for as long as it takes (ADR 0283).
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

impl Records {
    /// `session`'s record, with the Workspace that holds it.
    pub(crate) fn session(&self, session: SessionId) -> Option<(&WorkspaceEntry, &SessionRecord)> {
        self.workspaces
            .values()
            .find_map(|entry| Some((entry, entry.workspace.sessions.get(&session)?)))
    }
}

/// The records, locked for reading.
pub(crate) struct Reading<'a>(MutexGuard<'a, Records>);

impl Deref for Reading<'_> {
    type Target = Records;

    /// The records it holds.
    fn deref(&self) -> &Records {
        &self.0
    }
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
    /// reads `config.json`. Recovers durable follow-up queues before publication.
    /// Retains optional `locks` behind the returned store for its entire lifetime.
    ///
    /// # Errors
    ///
    /// Returns an error if the store, config directory or queue recovery fails.
    pub(crate) fn open(
        config: &Config,
        locks: Option<(DataLock, SocketLock)>,
    ) -> Result<Self, StartError> {
        let config_dir = &config.places.config_dir;
        std::fs::create_dir_all(config_dir).map_err(|source| StartError::Directory {
            path: config_dir.clone(),
            source,
        })?;
        let path = config.places.database();
        let mut store = Store::open(&path).map_err(|source| StartError::Store {
            path: path.clone(),
            source: Box::new(source),
        })?;
        crate::sessions::recover_queues(&mut store).map_err(|source| StartError::Store {
            path: path.clone(),
            source: Box::new(source),
        })?;
        let contents = store.contents().map_err(|source| StartError::Store {
            path: path.clone(),
            source: Box::new(source),
        })?;
        let interrupted =
            crate::automation::pickup::interrupted(&store).map_err(|source| StartError::Store {
                path,
                source: Box::new(source),
            })?;
        let mut records = Records::default();
        for (id, (project, place, personal)) in contents.projects {
            let Some(place) = place else {
                tracing::warn!(%id, "a Project has no place on this Machine; leaving it out");
                continue;
            };
            records.projects.insert(
                id,
                ProjectEntry {
                    project,
                    place,
                    personal,
                },
            );
        }
        let mut marks = contents.marks;
        let mut archives = contents.archives;
        for (id, (workspace, place)) in contents.workspaces {
            let Some(place) = place else {
                tracing::warn!(%id, "a Workspace has no place on this Machine; leaving it out");
                continue;
            };
            if !records.projects.contains_key(&workspace.project) {
                continue;
            }
            let live = workspace.lifecycle == Lifecycle::Live;
            let work = if live && !crate::workspaces::is_worktree(&place.path) {
                WorkState::Missing
            } else {
                WorkState::Ready
            };
            let settings = if work == WorkState::Ready && live {
                settings::read(&place.path)
            } else {
                Parsed::default()
            };
            records.workspaces.insert(
                id,
                WorkspaceEntry {
                    workspace,
                    place,
                    work,
                    setup: SetupState::NotRun,
                    settings,
                    mark: marks.remove(&id),
                    archive: archives.remove(&id),
                },
            );
        }
        let (data_lock, socket_lock) = locks.unzip();
        Ok(Self {
            store: Mutex::new(store),
            _data_lock: data_lock,
            _socket_lock: socket_lock,
            records: Mutex::new(records),
            recording: Mutex::default(),
            project_locks: Mutex::default(),
            workspace_locks: Mutex::default(),
            user_config: Mutex::new(
                user_config::read(&config.places.config_file()).unwrap_or_default(),
            ),
            gh_login: OnceCell::new(),
            setups: Mutex::default(),
            holds: Mutex::default(),
            asked_afar: Mutex::default(),
            interrupted: Mutex::new(interrupted.into_iter().collect()),
            tasks: Mutex::default(),
        })
    }

    /// The records, to read, for a short section.
    /// [`crate::workspaces::record`] writes the Workspaces, `projects` the
    /// Projects.
    pub(crate) fn records(&self) -> Reading<'_> {
        Reading(self.records_mut())
    }

    /// The records, to write, for a short section.
    pub(crate) fn records_mut(&self) -> MutexGuard<'_, Records> {
        lock(&self.records)
    }

    /// Held while a record changes and everyone who shows it is told, so
    /// memory and feeds change in the log's order. Taken before the store's
    /// or the records' lock (one of the two at a time), then the hub's, a
    /// feed's and the gate facts'; never while one of those is held.
    pub(crate) fn recording(&self) -> MutexGuard<'_, ()> {
        lock(&self.recording)
    }

    /// The store, for one write.
    pub(crate) fn store(&self) -> MutexGuard<'_, Store> {
        lock(&self.store)
    }

    /// The lock git writes to `project`'s repository take.
    pub(crate) fn project_lock(&self, project: ProjectId) -> Arc<AsyncMutex<()>> {
        Arc::clone(lock(&self.project_locks).entry(project).or_default())
    }

    /// `workspace`'s operation lock, unless another operation holds it.
    pub(crate) fn workspace_lock(
        &self,
        workspace: WorkspaceId,
    ) -> Result<OwnedMutexGuard<()>, Failure> {
        let mut locks = lock(&self.workspace_locks);
        Arc::clone(locks.entry(workspace).or_default())
            .try_lock_owned()
            .map_err(|_| Failure::WorkspaceBusy { workspace })
    }

    /// Whether an operation holds `workspace`'s lock, so its git and its
    /// record may disagree for now. The probe never makes a
    /// [`Self::workspace_lock`] fail: both try the lock under the map's.
    pub(crate) fn workspace_busy(&self, workspace: WorkspaceId) -> bool {
        lock(&self.workspace_locks)
            .get(&workspace)
            .is_some_and(|mutex| mutex.try_lock().is_err())
    }

    /// The last good `config.json`.
    pub(crate) fn user_config(&self) -> UserConfig {
        lock(&self.user_config).clone()
    }

    /// A newly read `config.json`.
    pub(crate) fn set_user_config(&self, config: UserConfig) {
        *lock(&self.user_config) = config;
    }

    /// The setup scripts running.
    pub(crate) fn setups(&self) -> MutexGuard<'_, HashMap<WorkspaceId, Running>> {
        lock(&self.setups)
    }

    /// The Workspaces held for a Move.
    pub(crate) fn holds(&self) -> MutexGuard<'_, HashMap<WorkspaceId, Held>> {
        lock(&self.holds)
    }

    /// Notes that another Machine of the Fleet asked for `workspace`.
    pub(crate) fn asked_from_another_machine(&self, workspace: WorkspaceId) {
        lock(&self.asked_afar).insert(workspace);
    }

    /// Whether another Machine of the Fleet asked for `workspace`.
    pub(crate) fn was_asked_from_another_machine(&self, workspace: WorkspaceId) -> bool {
        lock(&self.asked_afar).contains(&workspace)
    }

    /// Notes that the start of `workspace` was interrupted.
    pub(crate) fn note_interrupted(&self, workspace: WorkspaceId) {
        lock(&self.interrupted).insert(workspace);
    }

    /// Whether `workspace` holds no issue: its start was interrupted and it
    /// has no Session.
    pub(crate) fn released(&self, workspace: &Workspace) -> bool {
        workspace.sessions.is_empty() && lock(&self.interrupted).contains(&workspace.id)
    }

    /// Refuses a request that would change `workspace` or start work in it
    /// while a Move holds it: the check every choke point makes (ADR 0194).
    ///
    /// # Errors
    ///
    /// `Failure::Move(MoveFailure::Moving)` when the Workspace is held.
    pub(crate) fn refuse_if_held(&self, workspace: WorkspaceId) -> Result<(), Failure> {
        if lock(&self.holds).contains_key(&workspace) {
            Err(Failure::Move(MoveFailure::Moving { workspace }))
        } else {
            Ok(())
        }
    }

    /// Stops `task` with the daemon and discards completed tasks' handles.
    pub(crate) fn keep_task(&self, task: AbortHandle) {
        let mut tasks = lock(&self.tasks);
        tasks.retain(|task| !task.is_finished());
        tasks.push(task);
    }

    /// Stops every task kept with [`State::keep_task`].
    pub(crate) fn stop_tasks(&self) {
        for task in lock(&self.tasks).drain(..) {
            task.abort();
        }
    }
}
